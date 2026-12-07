//! Development mailer. Real delivery is out of scope; instead every email is:
//! 1. printed to the console (look for `DEV EMAIL` in the API logs),
//! 2. recorded in the `email_logs` table *without* the code (audit trail only),
//! 3. kept in an in-memory outbox that `GET /dev/email-logs/latest` reads.
//!
//! Keeping the readable copy in memory means the plaintext code is never persisted.
//! Swapping in SMTP/Mailtrap later only means changing `send_login_code`.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::repo;

const OUTBOX_CAPACITY: usize = 100;

#[derive(Debug, Clone, Serialize)]
pub struct DevEmail {
    pub id: Uuid,
    pub to: String,
    pub subject: String,
    pub body: String,
    pub code: String,
    pub login_challenge_id: Uuid,
    pub sent_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Clone, Default)]
pub struct Mailer {
    outbox: Arc<Mutex<VecDeque<DevEmail>>>,
}

impl Mailer {
    pub async fn send_login_code(
        &self,
        db: &PgPool,
        to: &str,
        code: &str,
        login_challenge_id: Uuid,
        expires_at: DateTime<Utc>,
    ) -> anyhow::Result<()> {
        let subject = "Your login verification code";
        let body = format!(
            "Your verification code is {code}. It expires at {} and can only be used once.",
            expires_at.format("%H:%M:%S UTC")
        );

        let id = repo::email_logs::insert(db, to, subject, "login_2fa", Some(login_challenge_id))
            .await?;

        tracing::info!(
            target: "dev_email",
            to,
            %login_challenge_id,
            code,
            "DEV EMAIL: {subject}"
        );

        let mut outbox = self.outbox.lock().expect("outbox lock poisoned");
        if outbox.len() == OUTBOX_CAPACITY {
            outbox.pop_front();
        }
        outbox.push_back(DevEmail {
            id,
            to: to.to_string(),
            subject: subject.to_string(),
            body,
            code: code.to_string(),
            login_challenge_id,
            sent_at: Utc::now(),
            expires_at,
        });
        Ok(())
    }

    /// Most recent email, optionally only for one recipient.
    pub fn latest(&self, recipient: Option<&str>) -> Option<DevEmail> {
        let outbox = self.outbox.lock().expect("outbox lock poisoned");
        outbox
            .iter()
            .rev()
            .find(|mail| recipient.map_or(true, |r| mail.to.eq_ignore_ascii_case(r)))
            .cloned()
    }

    pub fn clear(&self) {
        self.outbox.lock().expect("outbox lock poisoned").clear();
    }
}
