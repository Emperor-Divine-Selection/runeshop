use std::sync::Arc;

use media::MediaStore;
use sea_orm::DatabaseConnection;

use crate::mailer::Mailer;
use crate::service::credential::login_attempt::LoginAttemptStore;
use crate::service::credential::session::SessionStore;
use crate::service::credential::setup_token::SetupTokenStore;

/// identity 的共享状态：进程级依赖都放这里。
///
/// `db` 是 PG 连接池，`sessions` 是 Valkey 连接 —— 两者内部都是 Arc，
/// clone 只加引用计数，不新建连接。
pub struct IdentityState {
    pub db: DatabaseConnection,
    pub sessions: SessionStore,
    /// 邀请链接用的一次性 token（`setup:{token}`）
    pub setup_tokens: SetupTokenStore,
    /// 登录失败计数（`login:fail:{role}:{username}`）
    pub login_attempts: LoginAttemptStore,
    /// 发信器（审批通过后的邀请邮件）
    pub mailer: Mailer,
    /// 商户端地址，用来拼设密链接
    pub merchant_app_url: String,
    /// 图片仓库：头像上传 / 删除 / 拼公开地址
    pub media: Arc<MediaStore>,
}
