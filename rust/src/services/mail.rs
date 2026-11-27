//! Verification-code delivery over SMTP (`verifiedEmailSender` in the legacy wiring).
//!
//! The original templates lived inside the `cn.dustlight.captcha` library
//! (`mail/EmailCode.html`, `mail/ChangeEmail.html`, `mail/ResetPasswordByEmail.html`).
//! Equivalent inline templates are rendered here so the project stays self contained.

use lettre::message::{Mailbox, MultiPart, SinglePart, header::ContentType};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::config::SmtpConfig;
use crate::error::{ApiError, Result};

#[derive(Debug, Clone, Copy)]
pub enum MailScene {
    Register,
    ChangeEmail,
    ResetPassword,
}

impl MailScene {
    pub fn subject(self) -> &'static str {
        match self {
            MailScene::Register => "邮箱注册",
            MailScene::ChangeEmail => "更换用户邮箱",
            MailScene::ResetPassword => "重置密码",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            MailScene::Register => "欢迎注册",
            MailScene::ChangeEmail => "更换邮箱",
            MailScene::ResetPassword => "重置密码",
        }
    }

    pub fn intro(self) -> &'static str {
        match self {
            MailScene::Register => "您正在使用该邮箱注册账号，验证码如下：",
            MailScene::ChangeEmail => "您正在更换账号绑定的邮箱，验证码如下：",
            MailScene::ResetPassword => "您正在重置账号密码，验证码如下：",
        }
    }
}

pub struct Mailer {
    transport: Option<AsyncSmtpTransport<Tokio1Executor>>,
    from: Option<Mailbox>,
}

impl Mailer {
    pub fn new(cfg: &SmtpConfig) -> Self {
        if cfg.host.trim().is_empty() {
            return Self { transport: None, from: None };
        }
        let from_addr = if cfg.from.trim().is_empty() {
            cfg.user.clone()
        } else {
            cfg.from.clone()
        };
        let from = from_addr.parse::<Mailbox>().ok();

        let builder = if cfg.starttls {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&cfg.host)
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::relay(&cfg.host)
        };

        let transport = builder.ok().map(|b| {
            let b = if cfg.port > 0 { b.port(cfg.port) } else { b };
            if cfg.user.trim().is_empty() {
                b.build()
            } else {
                b.credentials(lettre::transport::smtp::authentication::Credentials::new(
                    cfg.user.clone(),
                    cfg.pass.clone(),
                ))
                .build()
            }
        });

        Self { transport, from }
    }

    pub fn is_configured(&self) -> bool {
        self.transport.is_some() && self.from.is_some()
    }

    pub async fn send_code(&self, to: &str, scene: MailScene, code: &str) -> Result<()> {
        let (Some(transport), Some(from)) = (self.transport.as_ref(), self.from.as_ref()) else {
            return Err(ApiError::internal(
                "smtp is not configured, cannot send the verification code",
            ));
        };
        let to: Mailbox = to
            .parse()
            .map_err(|e| ApiError::internal(format!("invalid email address: {e}")))?;
        let message = Message::builder()
            .from(from.clone())
            .to(to)
            .subject(scene.subject())
            .multipart(MultiPart::alternative().singlepart(
                SinglePart::builder()
                    .header(ContentType::TEXT_HTML)
                    .body(render_html(scene, code)),
            ))
            .map_err(|e| ApiError::internal(format!("cannot build mail: {e}")))?;

        transport
            .send(message)
            .await
            .map(|_| ())
            .map_err(|e| ApiError::internal(format!("cannot send mail: {e}")))
    }
}

fn render_html(scene: MailScene, code: &str) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="zh-CN">
<head><meta charset="utf-8"><title>{subject}</title></head>
<body style="margin:0;padding:24px;background:#f5f7fa;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,'Helvetica Neue',Arial,sans-serif;">
  <table role="presentation" width="100%" cellpadding="0" cellspacing="0">
    <tr><td align="center">
      <table role="presentation" width="480" cellpadding="0" cellspacing="0" style="background:#ffffff;border-radius:8px;padding:32px;">
        <tr><td style="font-size:20px;font-weight:600;color:#1f2d3d;padding-bottom:12px;">{title}</td></tr>
        <tr><td style="font-size:14px;color:#5a6a7b;line-height:22px;">{intro}</td></tr>
        <tr><td style="padding:24px 0;text-align:center;">
          <span style="display:inline-block;padding:12px 24px;background:#f0f4ff;border-radius:6px;font-size:28px;letter-spacing:8px;font-weight:700;color:#2d5be3;">{code}</span>
        </td></tr>
        <tr><td style="font-size:12px;color:#96a2b0;line-height:20px;">
          验证码将在几分钟后失效，请勿泄露给他人。若非本人操作，请忽略本邮件。
        </td></tr>
      </table>
    </td></tr>
  </table>
</body>
</html>"#,
        subject = scene.subject(),
        title = scene.title(),
        intro = scene.intro(),
        code = code
    )
}