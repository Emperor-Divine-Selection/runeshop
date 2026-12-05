use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::{Alias, Expr, ExprTrait, OnConflict};
use sea_orm::{ConnectionTrait, EntityTrait};
use uuid::Uuid;

use crate::model::shop_visibility::{ActiveModel, Column, Entity};
use crate::store::error::StoreError;

/// 应用一条店铺状态事件。
///
/// `event_seq` 只增不减：旧事件或重复事件不会覆盖新状态。
pub async fn upsert<C: ConnectionTrait>(
    db: &C,
    shop_id: Uuid,
    status: &str,
    event_seq: i64,
) -> Result<(), StoreError> {
    Entity::insert(ActiveModel {
        shop_id: Set(shop_id),
        status: Set(status.to_owned()),
        event_seq: Set(event_seq),
        ..Default::default()
    })
    .on_conflict(
        OnConflict::column(Column::ShopId)
            .update_columns([Column::Status, Column::EventSeq])
            .action_cond_where(
                Expr::col((Alias::new("excluded"), Column::EventSeq))
                    .gt(Expr::col((Alias::new("shop_visibility"), Column::EventSeq))),
            )
            .to_owned(),
    )
    .exec(db)
    .await?;

    Ok(())
}
