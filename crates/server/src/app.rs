use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use irodori_core::hex;
use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::{Semaphore, broadcast, mpsc};

use crate::display::Hub;
use crate::store::Store;

#[derive(Clone)]
pub struct App(Arc<Inner>);

pub struct Inner {
    db: Mutex<Connection>,
    pub store: Store,
    pub hub: Hub,
    /// News for the open studios.
    pub live: broadcast::Sender<Value>,
    pub jobs: mpsc::UnboundedSender<(String, tempfile::TempPath)>,
    /// How many files are sent to displays at the same time; the others are asked to come back.
    pub sending: Arc<Semaphore>,
    pub failed_logins: Mutex<HashMap<String, (u32, i64)>>,
}

impl std::ops::Deref for App {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl App {
    pub fn new(db: Connection, store: Store, jobs: mpsc::UnboundedSender<(String, tempfile::TempPath)>, senders: usize) -> Self {
        Self(Arc::new(Inner { db: Mutex::new(db), store, hub: Hub::default(), live: broadcast::Sender::new(256), jobs, sending: Arc::new(Semaphore::new(senders)), failed_logins: Mutex::default() }))
    }

    /// Statements here take microseconds, so they run without moving to another thread. Never hold this over an await.
    pub fn db(&self) -> MutexGuard<'_, Connection> {
        self.0.db.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    pub fn tell(&self, news: Value) {
        let _ = self.live.send(news);
    }

    pub fn log(&self, db: &Connection, who: &str, what: &str) -> rusqlite::Result<()> {
        db.prepare_cached("INSERT INTO log (at, who, what) VALUES (?, ?, ?)")?.execute((now(), who, what))?;
        self.tell(json!({ "type": "changed" }));
        Ok(())
    }
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
pub fn random(bytes: usize) -> String {
    hex(&(0..bytes).map(|_| rand::random::<u8>()).collect::<Vec<_>>())
}
pub fn hashed(token: &str) -> String {
    hex(&Sha256::digest(token))
}

/// An answer that is not what the caller hoped for, with a sentence for the person in front of the screen.
#[derive(Debug)]
pub struct Problem(pub StatusCode, pub String);
pub type Answer<T> = Result<T, Problem>;

pub fn bad<T>(text: impl Into<String>) -> Answer<T> {
    Err(Problem(StatusCode::UNPROCESSABLE_ENTITY, text.into()))
}
pub fn missing(what: &str) -> Problem {
    Problem(StatusCode::NOT_FOUND, format!("{what}が見つかりません"))
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}
impl<E: Into<anyhow::Error>> From<E> for Problem {
    fn from(e: E) -> Self {
        tracing::error!("{:#}", e.into());
        Self(StatusCode::INTERNAL_SERVER_ERROR, "サーバーで問題が起きました".into())
    }
}
