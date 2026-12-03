use std::time::Duration;

use lettre::message::Mailbox;
use lettre::message::header::ContentType;
use lettre::transport::smtp::AsyncSmtpTransport;
use lettre::{AsyncTransport, Message, Tokio1Executor};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MailerError {
    #[error("[Config] {0}")]
    Config(String),

    #[error("[Technical] {0}")]
    Address(#[from] lettre::address::AddressError),

    #[error("[Technical] {0}")]
    Message(#[from] lettre::error::Error),

    #[error("[Technical] {0}")]
    Smtp(#[from] lettre::transport::smtp::Error),
}

/// SMTP 的加密方式。开发和生产的差别只在这里，不在代码结构。
#[derive(Debug, Clone, Copy)]
pub enum SmtpTls {
    /// 明文（开发期 Mailpit）
    None,
    /// STARTTLS（生产常见，587）
    StartTls,
}

impl SmtpTls {
    pub fn parse(raw: &str) -> Result<Self, MailerError> {
        match raw {
            "none" => Ok(Self::None),
            "starttls" => Ok(Self::StartTls),
            other => Err(MailerError::Config(format!(
                "邮件加密方式配置错误：SMTP_TLS 只能是 none 或 starttls，当前是 {other}"
            ))),
        }
    }
}

pub struct Mailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl Mailer {
    pub fn new(host: &str, port: u16, from: &str, tls: SmtpTls) -> Result<Self, MailerError> {
        let from: Mailbox = from.parse()?;

        let builder = match tls {
            SmtpTls::None => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host),
            SmtpTls::StartTls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)?,
        };

        let transport = builder
            .port(port)
            .timeout(Some(Duration::from_secs(3)))
            .build();

        Ok(Self { transport, from })
    }

    /// 发入驻邀请：纯文本 + 一条设密链接。
    pub async fn send_invite(&self, to: &str, link: &str) -> Result<(), MailerError> {
        let email = Message::builder()
            .from(self.from.clone())
            .to(to.parse::<Mailbox>()?)
            .subject("入驻申请已通过：设置你的登录密码")
            // 不写 charset，Mailpit / 客户端会按默认编码猜，中文会变乱码
            .header(ContentType::TEXT_PLAIN)
            .body(format!(
                "你的入驻申请已通过。\n\n\
                 请打开下面的链接设置登录密码：\n\
                 {link}\n\n\
                 链接有时效，过期后请联系运营重发。"
            ))?;

        self.transport.send(email).await?;
        Ok(())
    }
}
