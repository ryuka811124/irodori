//! Messages on the WebSocket between a display and the server.
//!
//! The server never sends "change this": it only says what the display should have. A message that gets lost
//! does no harm, because the next greeting compares both sides again.
use serde::{Deserialize, Serialize};

use crate::model::Emergency;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromDisplay {
    /// First message after every connection.
    Hello { version: String, active: Option<String>, width: u32, height: u32 },
    Ping { sent: i64 },
    Status(Status),
    /// The announcement is on the screen.
    Shown { emergency: String },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    /// Programme on the screen.
    pub active: Option<String>,
    /// Programme that is being fetched, and how far it is.
    pub next: Option<String>,
    pub done: u64,
    pub total: u64,
    pub cache: u64,
    pub clock_offset: i64,
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromServer {
    /// The complete wanted state.
    Want { name: String, programme: Option<String>, emergencies: Vec<Emergency> },
    Pong { sent: i64, server: i64 },
    /// Show your name for a few seconds, so that somebody in front of the wall can find you.
    Identify,
}
