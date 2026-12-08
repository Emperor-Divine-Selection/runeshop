use std::net::IpAddr;

use chrono::{Datelike, Months, NaiveDate, Utc};
use common::role::Role;
use sea_orm::ActiveValue::Set;
use sea_orm::{
    ActiveModelTrait, ConnectionTrait, DatabaseConnection, DbBackend, DbErr, Statement,
    TransactionTrait,
};
use uuid::Uuid;

use crate::model::login_audits::ActiveModel;
use crate::store::error::StoreError;

/// user_agent 可能很长；截断，避免单行过大。
const MAX_USER_AGENT_CHARS: usize = 512;

/// 登录审计保留月数（按月分区，整月删除）。
const RETENTION_MONTHS: u32 = 6;

pub async fn record<C: ConnectionTrait>(
    db: &C,
    role: Role,
    user_id: Uuid,
    username: &str,
    client_ip: Option<IpAddr>,
    user_agent: Option<&str>,
) -> Result<(), StoreError> {
    insert(
        db,
        role,
        Some(user_id),
        username,
        client_ip,
        user_agent,
        "success",
        None,
    )
    .await
}

pub async fn record_failure<C: ConnectionTrait>(
    db: &C,
    role: Role,
    user_id: Option<Uuid>,
    username: &str,
    reason: &str,
    client_ip: Option<IpAddr>,
    user_agent: Option<&str>,
) -> Result<(), StoreError> {
    insert(
        db,
        role,
        user_id,
        username,
        client_ip,
        user_agent,
        "failure",
        Some(reason),
    )
    .await
}

async fn insert<C: ConnectionTrait>(
    db: &C,
    role: Role,
    user_id: Option<Uuid>,
    username: &str,
    client_ip: Option<IpAddr>,
    user_agent: Option<&str>,
    outcome: &str,
    failure_reason: Option<&str>,
) -> Result<(), StoreError> {
    let user_agent =
        user_agent.map(|value| value.chars().take(MAX_USER_AGENT_CHARS).collect::<String>());
    let username = username.chars().take(32).collect::<String>();

    ActiveModel {
        id: Set(Uuid::now_v7()),
        created_at: Set(Utc::now().fixed_offset()),
        role: Set(role.as_str().to_owned()),
        user_id: Set(user_id),
        username: Set(username),
        ip: Set(client_ip.map(|ip| ip.to_string())),
        user_agent: Set(user_agent),
        outcome: Set(outcome.to_owned()),
        failure_reason: Set(failure_reason.map(str::to_owned)),
        ..Default::default()
    }
    .insert(db)
    .await?;

    Ok(())
}

/// 确保本月 + 下两个月的分区存在，并删除超过保留期的分区。
///
/// 多个 identity 副本同时启动时，`pg_advisory_xact_lock` 让只有一个实例执行 DDL；
/// 其余实例等它提交后进来，`IF NOT EXISTS` / `IF EXISTS` 保证幂等。
pub async fn ensure_partitions(db: &DatabaseConnection) -> Result<(), DbErr> {
    let txn = db.begin().await?;

    txn.execute_unprepared(
        "SELECT pg_advisory_xact_lock(hashtext('login_audits_partitions')::bigint)",
    )
    .await?;

    let today = Utc::now().date_naive();
    let month_start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1)
        .ok_or_else(|| DbErr::Custom("无法计算当月第一天".to_owned()))?;

    for offset in 0..=2 {
        create_partition(&txn, month_start, offset).await?;
    }

    drop_old_partitions(&txn, month_start).await?;

    txn.commit().await?;
    Ok(())
}

async fn create_partition<C: ConnectionTrait>(
    db: &C,
    month_start: NaiveDate,
    offset: u32,
) -> Result<(), DbErr> {
    let from = month_start
        .checked_add_months(Months::new(offset))
        .ok_or_else(|| DbErr::Custom("分区起始月份溢出".to_owned()))?;
    let to = from
        .checked_add_months(Months::new(1))
        .ok_or_else(|| DbErr::Custom("分区结束月份溢出".to_owned()))?;
    let name = format!("login_audits_{}", from.format("%Y_%m"));

    let sql = format!(
        "CREATE TABLE IF NOT EXISTS {name} PARTITION OF login_audits \
         FOR VALUES FROM ('{from}') TO ('{to}')"
    );
    db.execute_unprepared(&sql).await?;

    Ok(())
}

async fn drop_old_partitions<C: ConnectionTrait>(
    db: &C,
    month_start: NaiveDate,
) -> Result<(), DbErr> {
    let Some(cutoff) = month_start.checked_sub_months(Months::new(RETENTION_MONTHS)) else {
        return Ok(());
    };
    let cutoff_suffix = cutoff.format("%Y_%m").to_string();

    let rows = db
        .query_all_raw(Statement::from_string(
            DbBackend::Postgres,
            "SELECT child.relname AS name
               FROM pg_inherits
               JOIN pg_class parent ON parent.oid = inhparent
               JOIN pg_class child  ON child.oid  = inhrelid
              WHERE parent.relname = 'login_audits'",
        ))
        .await?;

    for row in rows {
        let name: String = row.try_get("", "name")?;
        let Some(suffix) = name.strip_prefix("login_audits_") else {
            continue;
        };
        if suffix.len() == 7 && suffix < cutoff_suffix.as_str() {
            db.execute_unprepared(&format!("DROP TABLE IF EXISTS \"{name}\""))
                .await?;
            tracing::info!(partition = %name, "已删除过期的登录记录");
        }
    }

    Ok(())
}
