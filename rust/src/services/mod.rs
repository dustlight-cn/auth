//! Application services: object storage, mail, SMS and the captcha/verification code logic.

pub mod captcha;
pub mod mail;
pub mod sms;
pub mod storage;

pub use captcha::{Captcha, CodeScene};
pub use mail::Mailer;
pub use sms::SmsSender;
pub use storage::Storage;