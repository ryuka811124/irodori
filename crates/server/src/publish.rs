//! Turns what is edited in the studio into one programme for each group, and hands it to the displays.
//! Until then, changes stay in the studio.
use std::collections::{BTreeMap, HashMap};

use axum::Json;
use axum::extract::{Path, State};
use irodori_core::{Content, File, Item, Layout, Playlist, Programme, Slot};
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::app::{Answer, App, missing, now};
use crate::auth::{Role, User};
use crate::docs;

pub const UTC_OFFSET: i32 = 9 * 60;
const KEPT: i64 = 20;

struct Ready {
    sha: String,
    size: u64,
    mime: String,
    video: bool,
    thumb: Option<String>,
}

pub fn build(db: &Connection, group: &str) -> Answer<Programme> {
    let g = docs::all::<docs::Group>(db, "group")?.remove(group).ok_or_else(|| missing("グループ"))?;
    let schedule: Vec<Slot> = docs::all::<docs::Entry>(db, "entry")?
        .into_iter()
        .filter(|(_, e)| e.groups.iter().any(|x| x == group))
        .map(|(id, e)| Slot { id, layout: e.layout, from: e.from, until: e.until, days: e.days, start: e.start, end: e.end % 1440, priority: e.priority })
        .collect();

    let wanted = |id: &str| g.fallback.as_deref() == Some(id) || schedule.iter().any(|s| s.layout == id);
    let layouts: BTreeMap<String, Layout> = docs::all::<docs::Layout>(db, "layout")?
        .into_iter()
        .filter(|(id, _)| wanted(id))
        .map(|(id, l)| (id, Layout { name: l.name, width: l.width, height: l.height, background: l.background, zones: l.zones }))
        .collect();

    let used: Vec<&String> = layouts.values().flat_map(|l| &l.zones).filter_map(|z| match &z.content {
        Content::Playlist { playlist } => playlist.as_ref(),
        _ => None,
    }).collect();
    let media = ready(db)?;
    let mut files = BTreeMap::new();
    let mut playlists = BTreeMap::new();
    for (id, p) in docs::all::<docs::Playlist>(db, "playlist")?.into_iter().filter(|(id, _)| used.contains(&id)) {
        let mut items = vec![];
        for i in p.items {
            let Some(m) = media.get(&i.media) else { continue }; // still being converted, or it failed
            files.insert(m.sha.clone(), File { size: m.size, mime: m.mime.clone() });
            items.push(Item { file: m.sha.clone(), poster: m.thumb.clone().filter(|_| m.video), video: m.video, ms: i.ms, fit: i.fit });
        }
        playlists.insert(id, Playlist { name: p.name, items });
    }
    Ok(Programme { group: group.into(), utc_offset: UTC_OFFSET, fallback: g.fallback, layouts, playlists, schedule, files })
}

fn ready(db: &Connection) -> Answer<HashMap<String, Ready>> {
    let mut q = db.prepare_cached("SELECT id, sha, size, mime, kind = 'video', thumb FROM media WHERE state = 'ready'")?;
    let rows = q.query_map([], |r| Ok((r.get(0)?, Ready { sha: r.get(1)?, size: r.get::<_, i64>(2)? as u64, mime: r.get(3)?, video: r.get(4)?, thumb: r.get(5)? })))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn released(db: &Connection, group: &str) -> Answer<Option<(String, String)>> {
    Ok(db.prepare_cached("SELECT hash, body FROM releases WHERE grp = ? ORDER BY id DESC LIMIT 1")?.query_row([group], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
}

pub fn programme(db: &Connection, hash: &str) -> Answer<String> {
    db.prepare_cached("SELECT body FROM releases WHERE hash = ? LIMIT 1")?.query_row([hash], |r| r.get(0)).optional()?.ok_or_else(|| missing("番組"))
}

/// What the studio shows about each group: the version in use, and whether there are changes to publish.
pub fn states(db: &Connection) -> Answer<Value> {
    let mut out = serde_json::Map::new();
    for id in docs::all::<docs::Group>(db, "group")?.keys() {
        let last = db.prepare_cached("SELECT hash, at, author FROM releases WHERE grp = ? ORDER BY id DESC LIMIT 1")?.query_row([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?))).optional()?;
        let draft = build(db, id)?.hash();
        let (hash, at, author) = last.map_or((None, None, None), |(h, a, w)| (Some(h), Some(a), Some(w)));
        out.insert(id.clone(), json!({ "changed": hash.as_ref() != Some(&draft), "hash": hash, "at": at, "author": author, "draft": draft }));
    }
    Ok(out.into())
}

fn release(app: &App, db: &Connection, group: &str, p: &Programme, author: &str) -> Answer<bool> {
    let hash = p.hash();
    if released(db, group)?.is_some_and(|(h, _)| h == hash) {
        return Ok(false);
    }
    db.execute("INSERT INTO releases (grp, hash, body, at, author) VALUES (?, ?, ?, ?, ?)", (group, &hash, serde_json::to_string(p)?, now(), author))?;
    db.execute("DELETE FROM releases WHERE grp = ?1 AND id NOT IN (SELECT id FROM releases WHERE grp = ?1 ORDER BY id DESC LIMIT ?2)", (group, KEPT))?;
    app.hub.wake(|d| d.group.as_deref() == Some(group));
    Ok(true)
}

#[derive(Deserialize)]
pub struct Publish {
    groups: Vec<String>,
}

pub fn publish_groups(app: &App, groups: &[String], author: &str) -> Answer<usize> {
    let db = app.db();
    let mut names = vec![];
    for g in groups {
        if release(app, &db, g, &build(&db, g)?, author)? {
            names.push(docs::all::<docs::Group>(&db, "group")?[g].name.clone());
        }
    }
    if !names.is_empty() {
        app.log(&db, author, &format!("配信: {}", names.join("、")))?;
    }
    Ok(names.len())
}

pub async fn publish(State(app): State<App>, user: User, Json(p): Json<Publish>) -> Answer<Json<Value>> {
    user.must_be(Role::Admin)?;
    Ok(Json(json!({ "published": publish_groups(&app, &p.groups, &user.name)? })))
}

pub async fn history(State(app): State<App>, _: User, Path(group): Path<String>) -> Answer<Json<Value>> {
    let db = app.db();
    let mut q = db.prepare_cached("SELECT id, hash, at, author FROM releases WHERE grp = ? ORDER BY id DESC")?;
    let rows = q.query_map([group], |r| Ok(json!({ "id": r.get::<_, i64>(0)?, "hash": r.get::<_, String>(1)?, "at": r.get::<_, i64>(2)?, "author": r.get::<_, String>(3)? })))?;
    Ok(Json(rows.collect::<Result<Vec<_>, _>>()?.into()))
}

/// Puts an earlier version back on the screens. What is being edited in the studio stays as it is.
pub async fn restore(State(app): State<App>, user: User, Path((group, id)): Path<(String, i64)>) -> Answer<()> {
    user.must_be(Role::Admin)?;
    let db = app.db();
    let body: String = db.query_row("SELECT body FROM releases WHERE id = ? AND grp = ?", (id, &group), |r| r.get(0)).optional()?.ok_or_else(|| missing("版"))?;
    if release(&app, &db, &group, &serde_json::from_str(&body)?, &user.name)? {
        app.log(&db, &user.name, &format!("「{}」を前の版に戻しました", docs::all::<docs::Group>(&db, "group")?[&group].name))?;
    }
    Ok(())
}

pub async fn one(State(app): State<App>, _: User, Path(hash): Path<String>) -> Answer<([(&'static str, &'static str); 2], String)> {
    Ok(([("content-type", "application/json"), ("cache-control", "private, max-age=31536000, immutable")], programme(&app.db(), &hash)?))
}

#[derive(Deserialize)]
pub struct When {
    at: Option<i64>,
}

/// The unpublished state of a group at any time, for looking ahead in the calendar.
pub async fn draft(State(app): State<App>, _: User, Path(group): Path<String>, axum::extract::Query(w): axum::extract::Query<When>) -> Answer<Json<Value>> {
    let p = build(&app.db(), &group)?;
    let at = irodori_core::schedule::now(&p, w.at.unwrap_or_else(now));
    Ok(Json(json!({ "programme": p, "now": at })))
}
