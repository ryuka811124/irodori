//! Groups, playlists, layouts and schedule entries. Each is edited and saved as a whole; a version number makes
//! sure that nobody overwrites what somebody else has saved in the meantime.
use std::collections::BTreeMap;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use chrono::NaiveDate;
use irodori_core::{Content, Zone};
use rusqlite::{Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::app::{Answer, App, Problem, bad, missing};
use crate::auth::{Role, User};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub site: String,
    pub portrait: bool,
    /// Layout for the time when nothing is scheduled.
    pub fallback: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Playlist {
    pub name: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub media: String,
    pub ms: u64,
    pub fit: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub background: String,
    pub zones: Vec<Zone>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub groups: Vec<String>,
    pub layout: String,
    pub from: NaiveDate,
    pub until: Option<NaiveDate>,
    pub days: u8,
    pub start: u16,
    pub end: u16,
    pub priority: u8,
    pub color: String,
}

pub fn all<T: DeserializeOwned>(db: &Connection, kind: &str) -> Answer<BTreeMap<String, T>> {
    let mut q = db.prepare_cached("SELECT id, body FROM docs WHERE kind = ?")?;
    let rows = q.query_map([kind], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    rows.map(|r| r.map_err(Problem::from).and_then(|(id, body)| Ok((id, serde_json::from_str(&body)?)))).collect()
}

pub fn raw(db: &Connection, kind: &str) -> Answer<Vec<Value>> {
    let mut q = db.prepare_cached("SELECT id, version, body FROM docs WHERE kind = ? ORDER BY json_extract(body, '$.name')")?;
    let rows = q.query_map([kind], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))?;
    rows.map(|r| {
        let (id, version, body) = r?;
        let mut v: Value = serde_json::from_str(&body)?;
        (v["id"], v["version"]) = (json!(id), json!(version));
        Ok(v)
    })
    .collect()
}

fn exists(db: &Connection, kind: &str, id: &str) -> Answer<bool> {
    Ok(db.prepare_cached("SELECT 1 FROM docs WHERE kind = ? AND id = ?")?.exists((kind, id))?)
}

fn named(name: &str) -> Answer<()> {
    if name.trim().is_empty() || name.chars().count() > 60 { bad("名前を 1〜60 文字で入力してください") } else { Ok(()) }
}

fn color(c: &str) -> bool {
    matches!(c.len(), 7 | 9) && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// Checks a document and brings it into its exact form (unknown fields are dropped).
fn checked(db: &Connection, kind: &str, body: Value) -> Answer<Value> {
    fn read<T: DeserializeOwned>(v: Value) -> Answer<T> {
        serde_json::from_value(v).map_err(|e| Problem(StatusCode::UNPROCESSABLE_ENTITY, format!("内容を読み取れません: {e}")))
    }
    Ok(match kind {
        "group" => {
            let g: Group = read(body)?;
            named(&g.name)?;
            named(&g.site)?;
            if let Some(l) = &g.fallback && !exists(db, "layout", l)? {
                return Err(missing("レイアウト"));
            }
            serde_json::to_value(g)?
        }
        "playlist" => {
            let p: Playlist = read(body)?;
            named(&p.name)?;
            for i in &p.items {
                if !db.prepare_cached("SELECT 1 FROM media WHERE id = ?")?.exists([&i.media])? {
                    return Err(missing("素材"));
                }
                if !(1_000..=3_600_000).contains(&i.ms) || !["cover", "contain"].contains(&i.fit.as_str()) {
                    return bad("表示時間は 1 秒から 1 時間の間で指定してください");
                }
            }
            serde_json::to_value(p)?
        }
        "layout" => {
            let l: Layout = read(body)?;
            named(&l.name)?;
            if !(320..=7680).contains(&l.width) || !(320..=7680).contains(&l.height) || !color(&l.background) {
                return bad("画面の大きさか背景色が正しくありません");
            }
            for z in &l.zones {
                if z.w < 40 || z.h < 40 || z.x < 0 || z.y < 0 || z.x + z.w > l.width as i32 || z.y + z.h > l.height as i32 {
                    return bad("領域が画面からはみ出しています");
                }
                let good = match &z.content {
                    Content::Playlist { playlist: Some(p) } => exists(db, "playlist", p)?,
                    Content::Playlist { playlist: None } => true,
                    Content::Text { text, size, color: c, fill, .. } | Content::Ticker { text, size, color: c, fill, .. } => text.chars().count() <= 500 && (8..=600).contains(size) && color(c) && color(fill),
                    Content::Clock { size, color: c, fill, .. } => (8..=600).contains(size) && color(c) && color(fill),
                };
                if !good {
                    return bad("領域の内容が正しくありません");
                }
            }
            serde_json::to_value(l)?
        }
        "entry" => {
            let e: Entry = read(body)?;
            named(&e.name)?;
            if !exists(db, "layout", &e.layout)? {
                return Err(missing("レイアウト"));
            }
            for g in &e.groups {
                if !exists(db, "group", g)? {
                    return Err(missing("グループ"));
                }
            }
            if e.groups.is_empty() || e.days == 0 || e.days > 127 || e.start >= 1440 || e.end > 1440 || e.until.is_some_and(|u| u < e.from) || !color(&e.color) {
                return bad("グループ・曜日・時刻・期間を確認してください");
            }
            serde_json::to_value(e)?
        }
        _ => return Err(missing("項目")),
    })
}

fn title(kind: &str) -> &'static str {
    match kind {
        "group" => "グループ",
        "playlist" => "プレイリスト",
        "layout" => "レイアウト",
        _ => "スケジュール",
    }
}

pub fn write(db: &Connection, kind: &str, id: &str, version: i64, body: Value) -> Answer<i64> {
    if id.is_empty() || id.len() > 40 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return bad("番号が正しくありません");
    }
    let body = checked(db, kind, body)?.to_string();
    let n = if version == 0 {
        db.execute("INSERT INTO docs VALUES (?, ?, 1, ?) ON CONFLICT DO NOTHING", (kind, id, body))?
    } else {
        db.execute("UPDATE docs SET version = version + 1, body = ? WHERE kind = ? AND id = ? AND version = ?", (body, kind, id, version))?
    };
    if n == 0 {
        return Err(Problem(StatusCode::CONFLICT, "ほかの人が先に保存しました。最新の内容を読み込みました".into()));
    }
    Ok(version + 1)
}

#[derive(Deserialize)]
pub struct Save {
    version: i64,
    body: Value,
}

pub async fn save(State(app): State<App>, user: User, Path((kind, id)): Path<(String, String)>, Json(s): Json<Save>) -> Answer<Json<Value>> {
    user.must_be(if kind == "group" { Role::Admin } else { Role::Editor })?;
    let name = s.body["name"].as_str().unwrap_or_default().to_owned();
    let db = app.db();
    let version = write(&db, &kind, &id, s.version, s.body)?;
    app.log(&db, &user.name, &format!("{}「{name}」を{}", title(&kind), if version == 1 { "作成" } else { "変更" }))?;
    Ok(Json(json!({ "version": version })))
}

/// Who still needs this document? Deleting it would leave a hole there.
pub fn users_of(db: &Connection, kind: &str, id: &str) -> Answer<Vec<String>> {
    let mut found = vec![];
    match kind {
        "media" => found.extend(all::<Playlist>(db, "playlist")?.into_values().filter(|p| p.items.iter().any(|i| i.media == id)).map(|p| p.name)),
        "playlist" => found.extend(all::<Layout>(db, "layout")?.into_values().filter(|l| l.zones.iter().any(|z| matches!(&z.content, Content::Playlist { playlist: Some(p) } if p == id))).map(|l| l.name)),
        "layout" => {
            found.extend(all::<Entry>(db, "entry")?.into_values().filter(|e| e.layout == id).map(|e| e.name));
            found.extend(all::<Group>(db, "group")?.into_values().filter(|g| g.fallback.as_deref() == Some(id)).map(|g| g.name));
        }
        "group" => {
            found.extend(all::<Entry>(db, "entry")?.into_values().filter(|e| e.groups.iter().any(|g| g == id)).map(|e| e.name));
            let displays: i64 = db.query_row("SELECT count(*) FROM devices WHERE grp = ?", [id], |r| r.get(0))?;
            if displays > 0 {
                found.push(format!("{displays} 台の画面"));
            }
        }
        _ => {}
    }
    Ok(found)
}

pub async fn delete(State(app): State<App>, user: User, Path((kind, id)): Path<(String, String)>) -> Answer<()> {
    user.must_be(if kind == "group" { Role::Admin } else { Role::Editor })?;
    let db = app.db();
    let users = users_of(&db, &kind, &id)?;
    if !users.is_empty() {
        return Err(Problem(StatusCode::CONFLICT, format!("使用中のため削除できません: {}", users.join("、"))));
    }
    let name: Option<String> = db.query_row("DELETE FROM docs WHERE kind = ? AND id = ? RETURNING json_extract(body, '$.name')", (&kind, &id), |r| r.get(0)).optional()?;
    let name = name.ok_or_else(|| missing(title(&kind)))?;
    app.log(&db, &user.name, &format!("{}「{name}」を削除", title(&kind)))?;
    Ok(())
}
