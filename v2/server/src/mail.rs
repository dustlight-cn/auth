//! Outgoing mail. `mail.mode = log` writes the message to the server log (development and
//! clusters without SMTP); `mail.mode = smtp` sends it through `mail.smtp_host`.

use crate::config::MailConfig;
use crate::error::{ApiError, Result};

#[derive(Clone)]
pub struct Mailer {
    config: MailConfig,
}

impl Mailer {
    pub fn new(config: MailConfig) -> Self {
        Self { config }
    }

    pub fn log_mode(&self) -> bool {
        self.config.mode != "smtp" || self.config.smtp_host.trim().is_empty()
    }

    /// Send a plain text message; returns an error only when SMTP delivery fails.
    pub async fn send(&self, to: &str, subject: &str, body: &str) -> Result<()> {
        if self.log_mode() {
            tracing::info!(to, subject, body, "mail (log mode)");
            return Ok(());
        }
        use lettre::message::header::ContentType;
        use lettre::transport::smtp::authentication::Credentials;
        use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

        let from = self
            .config
            .from
            .parse()
            .map_err(|e| ApiError::internal(format!("invalid mail.from: {e}")))?;
        let message = Message::builder()
            .from(from)
            .to(to
                .parse()
                .map_err(|e| ApiError::input_invalid(format!("invalid email address: {e}")))?)
            .subject(subject)
            .header(ContentType::TEXT_PLAIN)
            .body(body.to_string())
            .map_err(|e| ApiError::internal(format!("cannot build message: {e}")))?;

        let mut builder = match self.config.smtp_security.as_str() {
            "tls" => AsyncSmtpTransport::<Tokio1Executor>::relay(&self.config.smtp_host)
                .map_err(|e| ApiError::internal(format!("smtp: {e}")))?,
            "none" => {
                AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&self.config.smtp_host)
            }
            _ => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&self.config.smtp_host)
                .map_err(|e| ApiError::internal(format!("smtp: {e}")))?,
        }
        .port(self.config.smtp_port);

        if !self.config.smtp_username.is_empty() {
            builder = builder.credentials(Credentials::new(
                self.config.smtp_username.clone(),
                self.config.smtp_password.clone(),
            ));
        }
        builder
            .build()
            .send(message)
            .await
            .map_err(|e| ApiError::internal(format!("cannot send mail: {e}")))?;
        Ok(())
    }
}
