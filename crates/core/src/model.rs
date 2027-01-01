use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Everything a display needs to work on its own. It is published as one unit and named by its own hash,
/// so "which version does this display show?" is a comparison of two strings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Programme {
    pub group: String,
    /// Local time of the schedule, in minutes east of UTC.
    pub utc_offset: i32,
    /// Shown when nothing is scheduled.
    pub fallback: Option<String>,
    pub layouts: BTreeMap<String, Layout>,
    pub playlists: BTreeMap<String, Playlist>,
    pub schedule: Vec<Slot>,
    /// Files by SHA-256. Two programmes that use the same file share it in the cache of the display.
    pub files: BTreeMap<String, File>,
}

impl Programme {
    pub fn hash(&self) -> String {
        hex(&Sha256::digest(serde_json::to_vec(self).expect("a programme is always valid JSON")))
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub size: u64,
    pub mime: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub background: String,
    pub zones: Vec<Zone>,
}

/// A rectangle on the screen, in pixels of the layout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(flatten)]
    pub content: Content,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Content {
    Playlist { playlist: Option<String> },
    Text { text: String, size: i32, color: String, fill: String, align: String },
    Ticker { text: String, size: i32, color: String, fill: String, speed: i32 },
    Clock { size: i32, color: String, fill: String, date: bool },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    pub name: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub file: String,
    /// Still picture of a video, for previews.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
    pub video: bool,
    pub ms: u64,
    /// "cover" fills the zone, "contain" shows everything.
    pub fit: String,
}

/// One line of the schedule: a layout, on these days, between these times.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub id: String,
    pub layout: String,
    pub from: NaiveDate,
    pub until: Option<NaiveDate>,
    /// Bit 0 is Monday.
    pub days: u8,
    /// Minutes after midnight. An end at or before the start is on the next day.
    pub start: u16,
    pub end: u16,
    pub priority: u8,
}

/// Announcements do not wait for a publication and are never part of a programme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Emergency {
    pub id: String,
    pub level: Level,
    pub title: String,
    pub body: String,
    /// Unix milliseconds. A display that is cut off still takes the announcement down at this time.
    pub until: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Notice,
    Warning,
    Critical,
}
