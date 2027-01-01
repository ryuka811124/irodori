//! The side of the server that talks to the displays.
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use axum::Json;
use axum::body::Body;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{FromRequestParts, Path, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;
use irodori_core::protocol::{FromDisplay, FromServer, Status};
use irodori_core::{Emergency, schedule};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::time::timeout;

use crate::app::{Answer, App, Problem, bad, hashed, missing, now, random};
use crate::auth::{Role, User, bearer};
use crate::publish;

/// Longer than three pings of a display.
const SILENCE: Duration = Duration::from_secs(16);

#[derive(Clone, Debug, Serialize)]
pub struct Device {
    pub id: String,
    pub name: Option<String>,
    pub group: Option<String>,
    pub width: u32,
    pub height: u32,
    pub seen: i64,
    pub online: bool,
    pub status: Status,
}

struct Link {
    device: Device,
    /// Raised when the wanted state may have changed. However often that happens, a slow display has one thing to do.
    wake: watch::Sender<u64>,
    identify: watch::Sender<u64>,
    serial: u64,
}

#[derive(Default)]
pub struct Hub {
    links: Mutex<HashMap<String, Link>>,
    shown: Mutex<HashMap<String, HashSet<String>>>,
    news: Mutex<HashSet<String>>,
}

impl Hub {
    pub fn wake(&self, which: impl Fn(&Device) -> bool) {
        for l in self.links.lock().unwrap().values().filter(|l| which(&l.device)) {
            l.wake.send_modify(|n| *n += 1);
        }
    }
    pub fn identify(&self, id: &str) -> bool {
        self.links.lock().unwrap().get(id).is_some_and(|l| { l.identify.send_modify(|n| *n += 1); true })
    }
    pub fn shown(&self, emergency: &str) -> usize {
        self.shown.lock().unwrap().get(emergency).map_or(0, HashSet::len)
    }
    fn touched(&self, id: &str) {
        self.news.lock().unwrap().insert(id.into());
    }
}

const COLUMNS: &str = "id, name, grp, width, height, seen, status";
fn row(r: &rusqlite::Row) -> rusqlite::Result<Device> {
    Ok(Device { id: r.get(0)?, name: r.get(1)?, group: r.get(2)?, width: r.get(3)?, height: r.get(4)?, seen: r.get(5)?, online: false, status: serde_json::from_str(&r.get::<_, String>(6)?).unwrap_or_default() })
}

/// All registered displays: live where there is a connection, else the last known state.
pub fn list(app: &App, db: &Connection) -> Answer<Vec<Device>> {
    let mut q = db.prepare_cached(&format!("SELECT {COLUMNS} FROM devices WHERE name IS NOT NULL ORDER BY name"))?;
    let links = app.hub.links.lock().unwrap();
    Ok(q.query_map([], row)?.map(|d| d.map(|d| links.get(&d.id).map_or(d, |l| l.device.clone()))).collect::<Result<_, _>>()?)
}

// ── registration ──
#[derive(Deserialize)]
pub struct Register {
    width: u32,
    height: u32,
    name: Option<String>,
    key: Option<String>,
}

/// Letters and digits that cannot be mistaken for each other.
fn code() -> String {
    const SIGNS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    (0..6).map(|_| SIGNS[rand::random::<u8>() as usize % SIGNS.len()] as char).collect()
}

pub async fn register(State(app): State<App>, Json(r): Json<Register>) -> Answer<Json<Value>> {
    if !(100..=16_000).contains(&r.width) || !(100..=16_000).contains(&r.height) {
        return bad("画面の大きさが正しくありません");
    }
    let (id, token) = (random(8), random(32));
    let db = app.db();
    db.execute("DELETE FROM devices WHERE name IS NULL AND seen < ?", [now() - 600_000])?;
    if let Some(key) = r.key {
        let group: Option<String> = db.query_row("UPDATE keys SET uses = uses - 1 WHERE key = ? AND uses > 0 AND until > ? RETURNING grp", (hashed(&key), now()), |r| r.get(0)).optional()?;
        let group = group.ok_or_else(|| Problem(StatusCode::FORBIDDEN, "登録キーが使えません".into()))?;
        let name = r.name.unwrap_or_else(|| format!("画面 {}", &id[..4]));
        db.execute("INSERT INTO devices (id, token, name, grp, width, height, created, seen) VALUES (?, ?, ?, ?, ?, ?, ?, ?)", (&id, hashed(&token), &name, group, r.width, r.height, now(), now()))?;
        app.tell(json!({ "type": "changed" }));
        return Ok(Json(json!({ "token": token, "name": name })));
    }
    let waiting: i64 = db.query_row("SELECT count(*) FROM devices WHERE name IS NULL", [], |r| r.get(0))?;
    if waiting >= 500 {
        return Err(Problem(StatusCode::TOO_MANY_REQUESTS, "登録待ちの画面が多すぎます".into()));
    }
    let code = code();
    db.execute("INSERT INTO devices (id, token, code, width, height, created, seen) VALUES (?, ?, ?, ?, ?, ?, ?)", (&id, hashed(&token), &code, r.width, r.height, now(), now()))?;
    Ok(Json(json!({ "token": token, "code": code })))
}

pub async fn approval(State(app): State<App>, parts: Parts) -> Answer<Json<Value>> {
    let name: Option<Option<String>> = app.db().query_row("UPDATE devices SET seen = ? WHERE token = ? RETURNING name", (now(), hashed(bearer(&parts).unwrap_or_default())), |r| r.get(0)).optional()?;
    Ok(Json(json!({ "name": name.ok_or_else(gone)? })))
}

fn gone() -> Problem {
    Problem(StatusCode::GONE, "この画面は登録されていません".into())
}

impl FromRequestParts<App> for Device {
    type Rejection = Problem;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Problem> {
        let token = bearer(parts).ok_or_else(gone)?;
        app.db().prepare_cached(&format!("SELECT {COLUMNS} FROM devices WHERE token = ? AND name IS NOT NULL"))?.query_row([hashed(token)], row).optional()?.ok_or_else(gone)
    }
}

// ── for the studio ──
#[derive(Deserialize)]
pub struct Approve {
    code: String,
    name: String,
    group: String,
}

fn check(db: &Connection, name: &str, group: &str) -> Answer<()> {
    if name.trim().is_empty() || name.chars().count() > 60 {
        return bad("画面の名前を入力してください");
    }
    if !db.prepare_cached("SELECT 1 FROM docs WHERE kind = 'group' AND id = ?")?.exists([group])? {
        return Err(missing("グループ"));
    }
    Ok(())
}

pub async fn approve(State(app): State<App>, user: User, Json(a): Json<Approve>) -> Answer<Json<Value>> {
    user.must_be(Role::Admin)?;
    let db = app.db();
    check(&db, &a.name, &a.group)?;
    let code = a.code.trim().to_uppercase().replace([' ', '-'], "");
    let id: Option<String> = db.query_row("UPDATE devices SET name = ?, grp = ?, code = NULL WHERE code = ? RETURNING id", (a.name.trim(), &a.group, code), |r| r.get(0)).optional()?;
    let id = id.ok_or_else(|| Problem(StatusCode::NOT_FOUND, "この番号の画面はありません。画面に出ている番号を確認してください".into()))?;
    app.log(&db, &user.name, &format!("画面「{}」を登録", a.name.trim()))?;
    Ok(Json(json!({ "id": id })))
}

#[derive(Deserialize)]
pub struct Edit {
    name: String,
    group: String,
}

pub async fn edit(State(app): State<App>, user: User, Path(id): Path<String>, Json(e): Json<Edit>) -> Answer<()> {
    user.must_be(Role::Admin)?;
    let db = app.db();
    check(&db, &e.name, &e.group)?;
    if db.execute("UPDATE devices SET name = ?, grp = ? WHERE id = ?", (e.name.trim(), &e.group, &id))? == 0 {
        return Err(missing("画面"));
    }
    if let Some(l) = app.hub.links.lock().unwrap().get_mut(&id) {
        (l.device.name, l.device.group) = (Some(e.name.trim().into()), Some(e.group));
        l.wake.send_modify(|n| *n += 1);
    }
    app.log(&db, &user.name, &format!("画面「{}」を変更", e.name.trim()))
        .map_err(Problem::from)
}

pub async fn remove(State(app): State<App>, user: User, Path(id): Path<String>) -> Answer<()> {
    user.must_be(Role::Admin)?;
    let db = app.db();
    let name: String = db.query_row("DELETE FROM devices WHERE id = ? RETURNING coalesce(name, '')", [&id], |r| r.get(0)).optional()?.ok_or_else(|| missing("画面"))?;
    app.hub.links.lock().unwrap().remove(&id); // closes the connection; the next one is answered with "gone"
    app.log(&db, &user.name, &format!("画面「{name}」の登録を解除"))?;
    Ok(())
}

pub async fn identify(State(app): State<App>, user: User, Path(id): Path<String>) -> Answer<()> {
    user.must_be(Role::Editor)?;
    if app.hub.identify(&id) { Ok(()) } else { Err(Problem(StatusCode::CONFLICT, "この画面は接続されていません".into())) }
}

#[derive(Deserialize)]
pub struct NewKey {
    group: String,
    uses: u32,
}

pub async fn new_key(State(app): State<App>, user: User, Json(k): Json<NewKey>) -> Answer<Json<Value>> {
    user.must_be(Role::Admin)?;
    let db = app.db();
    check(&db, "-", &k.group)?;
    if !(1..=5000).contains(&k.uses) {
        return bad("台数は 1〜5000 で指定してください");
    }
    let key = random(16);
    db.execute("INSERT INTO keys VALUES (?, ?, ?, ?)", (hashed(&key), &k.group, k.uses, now() + 24 * 3600 * 1000))?;
    app.log(&db, &user.name, &format!("登録キーを作成（{} 台分・24 時間）", k.uses))?;
    Ok(Json(json!({ "key": key })))
}

// ── announcements ──
pub fn active_emergencies(db: &Connection) -> Answer<Vec<(Emergency, Vec<String>, i64, String)>> {
    let mut q = db.prepare_cached("SELECT body, groups, at, author FROM emergencies WHERE ended IS NULL AND until > ? ORDER BY at")?;
    let rows = q.query_map([now()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?)))?;
    rows.map(|r| { let (b, g, at, who) = r?; Ok((serde_json::from_str(&b)?, serde_json::from_str(&g)?, at, who)) }).collect()
}

#[derive(Deserialize)]
pub struct Announce {
    level: irodori_core::Level,
    title: String,
    body: String,
    minutes: u32,
    groups: Vec<String>,
}

pub async fn announce(State(app): State<App>, user: User, Json(a): Json<Announce>) -> Answer<Json<Value>> {
    user.must_be(Role::Admin)?;
    if a.title.trim().is_empty() || a.title.chars().count() > 40 || a.body.chars().count() > 200 || a.groups.is_empty() || !(1..=1440).contains(&a.minutes) {
        return bad("見出し（40 文字まで）・本文（200 文字まで）・対象・時間を確認してください");
    }
    let e = Emergency { id: random(8), level: a.level, title: a.title.trim().into(), body: a.body.trim().into(), until: now() + i64::from(a.minutes) * 60_000 };
    let db = app.db();
    db.execute("INSERT INTO emergencies VALUES (?, ?, ?, ?, ?, ?, NULL)", (&e.id, serde_json::to_string(&e)?, serde_json::to_string(&a.groups)?, e.until, now(), &user.name))?;
    app.hub.wake(|d| d.group.as_ref().is_some_and(|g| a.groups.contains(g)));
    app.log(&db, &user.name, &format!("緊急放送「{}」を開始", e.title))?;
    Ok(Json(json!({ "id": e.id })))
}

pub async fn end_announcement(State(app): State<App>, user: User, Path(id): Path<String>) -> Answer<()> {
    user.must_be(Role::Admin)?;
    let db = app.db();
    let title: String = db.query_row("UPDATE emergencies SET ended = ? WHERE id = ? AND ended IS NULL RETURNING json_extract(body, '$.title')", (now(), &id), |r| r.get(0)).optional()?.ok_or_else(|| missing("緊急放送"))?;
    app.hub.shown.lock().unwrap().remove(&id);
    app.hub.wake(|_| true);
    app.log(&db, &user.name, &format!("緊急放送「{title}」を終了"))?;
    Ok(())
}

// ── connection ──
pub async fn socket(State(app): State<App>, device: Device, upgrade: WebSocketUpgrade) -> Response {
    upgrade.max_message_size(64 * 1024).on_upgrade(move |s| async move {
        let id = device.id.clone();
        static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let serial = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let Err(e) = converse(&app, device, s, serial).await {
            tracing::debug!("display {id}: {e:#}");
        }
        // the display may have come back on a new connection before this one was found dead
        let mut links = app.hub.links.lock().unwrap();
        if links.get(&id).is_some_and(|l| l.serial == serial) {
            let d = links.remove(&id).expect("just seen").device;
            drop(links);
            let _ = app.db().execute("UPDATE devices SET seen = ?, status = ? WHERE id = ?", (d.seen, serde_json::to_string(&d.status).unwrap_or_default(), &id));
        }
        app.hub.touched(&id);
    })
}

fn want(app: &App, id: &str) -> Answer<FromServer> {
    let db = app.db();
    let (name, group): (String, String) = db.prepare_cached("SELECT name, grp FROM devices WHERE id = ?")?.query_row([id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let programme = publish::released(&db, &group)?.map(|r| r.0);
    let emergencies = active_emergencies(&db)?.into_iter().filter(|e| e.1.contains(&group)).map(|e| e.0).collect();
    Ok(FromServer::Want { name, programme, emergencies })
}

async fn converse(app: &App, mut device: Device, mut socket: WebSocket, serial: u64) -> anyhow::Result<()> {
    let id = device.id.clone();
    (device.online, device.seen) = (true, now());
    let (wake, mut wake_rx) = watch::channel(0);
    let (identify, mut identify_rx) = watch::channel(0);
    app.hub.links.lock().unwrap().insert(id.clone(), Link { device, wake, identify, serial });
    wake_rx.mark_changed(); // the first answer does not wait for a change
    app.hub.touched(&id);
    let say = |m: &FromServer| Message::text(serde_json::to_string(m).expect("messages are always valid JSON"));
    loop {
        tokio::select! {
            r = wake_rx.changed() => {
                r?; // the display was removed, or has a newer connection
                let w = want(app, &id).map_err(|p| anyhow::anyhow!(p.1))?;
                socket.send(say(&w)).await?;
            }
            r = identify_rx.changed() => { r?; socket.send(say(&FromServer::Identify)).await?; }
            m = timeout(SILENCE, socket.recv()) => {
                let Message::Text(text) = m?.ok_or_else(|| anyhow::anyhow!("closed"))?? else { continue };
                match serde_json::from_str(&text)? {
                    FromDisplay::Ping { sent } => {
                        socket.send(say(&FromServer::Pong { sent, server: now() })).await?;
                        if let Some(l) = app.hub.links.lock().unwrap().get_mut(&id) { l.device.seen = now(); }
                    }
                    FromDisplay::Hello { active, width, height, .. } => {
                        if let Some(l) = app.hub.links.lock().unwrap().get_mut(&id) { (l.device.status.active, l.device.width, l.device.height) = (active, width, height); }
                        app.db().execute("UPDATE devices SET width = ?, height = ? WHERE id = ?", (width, height, &id))?;
                        app.hub.touched(&id);
                    }
                    FromDisplay::Status(s) => {
                        if let Some(l) = app.hub.links.lock().unwrap().get_mut(&id) { (l.device.status, l.device.seen) = (s, now()); }
                        app.hub.touched(&id);
                    }
                    FromDisplay::Shown { emergency } => {
                        app.hub.shown.lock().unwrap().entry(emergency).or_default().insert(id.clone());
                        app.hub.touched(&id);
                    }
                }
            }
        }
    }
}

/// Collects what has changed and tells the studios twice a second: three hundred displays that fetch a new
/// programme at the same time are one message, not thousands.
pub async fn report(app: App) {
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    let mut last_now = Value::Null;
    loop {
        tick.tick().await;
        if app.live.receiver_count() == 0 {
            last_now = Value::Null;
            continue;
        }
        let ids: HashSet<String> = std::mem::take(&mut *app.hub.news.lock().unwrap());
        if !ids.is_empty() && let Ok(all) = list(&app, &app.db()) {
            let changed: Vec<Device> = all.into_iter().filter(|d| ids.contains(&d.id)).collect();
            let shown: HashMap<String, usize> = app.hub.shown.lock().unwrap().iter().map(|(k, v)| (k.clone(), v.len())).collect();
            app.tell(json!({ "type": "devices", "devices": changed, "shown": shown }));
        }
        if let Ok(n) = on_air(&app.db()) && n != last_now {
            app.tell(json!({ "type": "now", "now": n }));
            last_now = n;
        }
    }
}

/// For each programme in use: which layout its schedule puts on the screen at this moment.
pub fn on_air(db: &Connection) -> Answer<Value> {
    let mut q = db.prepare_cached("SELECT hash, body FROM releases GROUP BY hash")?;
    let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = serde_json::Map::new();
    for r in rows {
        let (hash, body) = r?;
        out.insert(hash, serde_json::to_value(schedule::now(&serde_json::from_str(&body)?, now()))?);
    }
    Ok(out.into())
}

// ── programmes and files ──
pub async fn programme(State(app): State<App>, _: Device, Path(hash): Path<String>) -> Answer<([(&'static str, &'static str); 1], String)> {
    Ok(([("content-type", "application/json")], publish::programme(&app.db(), &hash)?))
}

pub async fn file(State(app): State<App>, device: Device, Path(sha): Path<String>, headers: HeaderMap) -> Answer<Response> {
    let allowed = match &device.group {
        Some(g) => publish::released(&app.db(), g)?.is_some_and(|(_, body)| body.contains(&sha)),
        None => false,
    };
    if !allowed || sha.len() != 64 {
        return Err(missing("ファイル"));
    }
    let Ok(Ok(permit)) = timeout(Duration::from_secs(2), app.sending.clone().acquire_owned()).await else {
        return Ok((StatusCode::SERVICE_UNAVAILABLE, [(header::RETRY_AFTER, "2")]).into_response());
    };
    send_file(&app, &sha, &headers, permit).await
}

/// One file or a part of it. `held` is released when the last byte has left, or when the display hangs up.
pub async fn send_file<T: Send + 'static>(app: &App, sha: &str, headers: &HeaderMap, held: T) -> Answer<Response> {
    let range = headers.get(header::RANGE).and_then(|h| h.to_str().ok()).and_then(|h| h.strip_prefix("bytes=")).and_then(|h| h.split_once('-'));
    let (from, to) = range.map_or((None, None), |(a, b)| (a.parse().ok(), b.parse().ok()));
    let found = match app.store.get(sha, from, to).await {
        Ok(f) => f,
        Err(object_store::Error::NotFound { .. }) => return Err(missing("ファイル")),
        Err(_) if from.is_some() => return Ok(StatusCode::RANGE_NOT_SATISFIABLE.into_response()),
        Err(e) => return Err(e.into()),
    };
    let mime: Option<String> = app.db().prepare_cached("SELECT mime FROM media WHERE sha = ?")?.query_row([sha], |r| r.get(0)).optional()?;
    let body = Body::from_stream(found.body.inspect(move |_| { let _ = &held; }));
    let mut answer = Response::builder()
        .header(header::CONTENT_TYPE, mime.unwrap_or_else(|| "image/webp".into()))
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "private, max-age=31536000, immutable")
        .header(header::CONTENT_LENGTH, found.range.end - found.range.start);
    if from.is_some() {
        answer = answer.status(StatusCode::PARTIAL_CONTENT).header(header::CONTENT_RANGE, format!("bytes {}-{}/{}", found.range.start, found.range.end - 1, found.size));
    }
    Ok(answer.body(body)?)
}
