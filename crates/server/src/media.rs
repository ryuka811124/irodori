//! Uploads. FFmpeg turns whatever arrives into the two formats that every display can show: WebP and WebM (VP9).
use std::collections::HashSet;
use std::path::Path as FilePath;
use std::process::Stdio;

use anyhow::{Context, Result, bail};
use axum::Json;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use irodori_core::hex;
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

use crate::app::{Answer, App, Problem, bad, missing, now, random};
use crate::auth::{Role, User};
use crate::display::send_file;
use crate::docs;

pub const LARGEST: usize = 2 << 30;

pub fn list(db: &Connection) -> Answer<Vec<Value>> {
    let mut q = db.prepare_cached("SELECT id, name, kind, state, progress, problem, sha, size, width, height, ms, thumb, created, author FROM media ORDER BY created DESC, name")?;
    let rows = q.query_map([], |r| {
        Ok(json!({ "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?, "state": r.get::<_, String>(3)?, "progress": r.get::<_, i64>(4)?,
            "problem": r.get::<_, Option<String>>(5)?, "sha": r.get::<_, Option<String>>(6)?, "size": r.get::<_, i64>(7)?, "width": r.get::<_, Option<i64>>(8)?, "height": r.get::<_, Option<i64>>(9)?,
            "ms": r.get::<_, Option<i64>>(10)?, "thumb": r.get::<_, Option<String>>(11)?, "created": r.get::<_, i64>(12)?, "author": r.get::<_, String>(13)? }))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn add(app: &App, name: &str, author: &str, file: tempfile::TempPath) -> Answer<String> {
    let extension = name.rsplit_once('.').map_or("", |x| x.1).to_lowercase();
    let kind = match extension.as_str() {
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "avif" => "image",
        "mp4" | "mov" | "webm" | "mkv" | "avi" | "m4v" => "video",
        _ => return bad("画像（JPEG・PNG・WebP など）か動画（MP4・MOV・WebM など）を選んでください"),
    };
    let (id, title) = (random(6), name.rsplit_once('.').map_or(name, |x| x.0).chars().take(60).collect::<String>());
    app.db().execute("INSERT INTO media (id, name, kind, state, created, author) VALUES (?, ?, ?, 'waiting', ?, ?)", (&id, title, kind, now(), author))?;
    app.jobs.send((id.clone(), file)).map_err(|_| anyhow::anyhow!("the converter has stopped"))?;
    Ok(id)
}

pub async fn upload(State(app): State<App>, user: User, mut form: Multipart) -> Answer<Json<Value>> {
    user.must_be(Role::Editor)?;
    let mut ids = vec![];
    while let Some(mut field) = form.next_field().await.map_err(|_| Problem(StatusCode::BAD_REQUEST, "アップロードが中断されました".into()))? {
        let Some(name) = field.file_name().map(str::to_owned) else { continue };
        let temp = tempfile::NamedTempFile::new()?.into_temp_path();
        let mut file = tokio::fs::File::create(&temp).await?;
        while let Some(part) = field.chunk().await.map_err(|e| Problem(e.status(), "ファイルを受け取れませんでした（2 GB まで）".into()))? {
            file.write_all(&part).await?;
        }
        file.flush().await?;
        ids.push(add(&app, &name, &user.name, temp)?);
        app.log(&app.db(), &user.name, &format!("素材「{name}」を追加"))?;
    }
    Ok(Json(json!({ "ids": ids })))
}

#[derive(Deserialize)]
pub struct Rename {
    name: String,
}

pub async fn rename(State(app): State<App>, user: User, Path(id): Path<String>, Json(r): Json<Rename>) -> Answer<()> {
    user.must_be(Role::Editor)?;
    if r.name.trim().is_empty() || r.name.chars().count() > 60 {
        return bad("名前を 1〜60 文字で入力してください");
    }
    let db = app.db();
    if db.execute("UPDATE media SET name = ? WHERE id = ?", (r.name.trim(), &id))? == 0 {
        return Err(missing("素材"));
    }
    app.log(&db, &user.name, &format!("素材の名前を「{}」に変更", r.name.trim()))?;
    Ok(())
}

pub async fn delete(State(app): State<App>, user: User, Path(id): Path<String>) -> Answer<()> {
    user.must_be(Role::Editor)?;
    let db = app.db();
    let users = docs::users_of(&db, "media", &id)?;
    if !users.is_empty() {
        return Err(Problem(StatusCode::CONFLICT, format!("使用中のため削除できません: {}", users.join("、"))));
    }
    let name: String = db.query_row("DELETE FROM media WHERE id = ? RETURNING name", [&id], |r| r.get(0)).optional()?.ok_or_else(|| missing("素材"))?;
    app.log(&db, &user.name, &format!("素材「{name}」を削除"))?;
    Ok(())
}

/// Files that somebody may still ask for: everything in the library, and everything in a published programme.
fn in_use(db: &Connection) -> Answer<HashSet<String>> {
    let mut keep: HashSet<String> = db.prepare("SELECT sha FROM media WHERE sha IS NOT NULL UNION SELECT thumb FROM media WHERE thumb IS NOT NULL")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for body in db.prepare("SELECT body FROM releases")?.query_map([], |r| r.get::<_, String>(0))? {
        let p: irodori_core::Programme = serde_json::from_str(&body?)?;
        keep.extend(p.playlists.into_values().flat_map(|l| l.items).filter_map(|i| i.poster));
        keep.extend(p.files.into_keys());
    }
    Ok(keep)
}

/// Once an hour: deletes from the storage what nothing refers to any more.
pub async fn sweep(app: App) {
    let hour = chrono::Duration::hours(1);
    loop {
        let keep = in_use(&app.db());
        if let Ok(keep) = keep {
            match app.store.sweep(hour, |f| keep.contains(f)).await {
                Ok(0) => {}
                Ok(n) => tracing::info!("{n} old files removed from the storage"),
                Err(e) => tracing::warn!("sweep: {e:#}"),
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
    }
}

#[derive(Deserialize)]
pub struct MediaKey {
    k: String,
}

/// For <img> and <video> in the studio, which cannot send a token in a header.
pub async fn file(State(app): State<App>, Path(sha): Path<String>, Query(q): Query<MediaKey>, headers: HeaderMap) -> Answer<Response> {
    if !app.db().prepare_cached("SELECT 1 FROM sessions WHERE media_key = ? AND until > ?")?.exists((q.k, now()))? {
        return Err(Problem(StatusCode::UNAUTHORIZED, "ログインしてください".into()));
    }
    send_file(&app, &sha, &headers, ()).await
}

// ── converter ──
/// One file after the other: FFmpeg already uses all the cores it can get.
pub async fn convert(app: App, mut jobs: mpsc::UnboundedReceiver<(String, tempfile::TempPath)>) {
    while let Some((id, source)) = jobs.recv().await {
        let set = |sql: &str, p: &dyn rusqlite::ToSql| {
            if let Err(e) = app.db().execute(sql, rusqlite::params![p, id]) {
                tracing::error!("{e}");
            }
            app.tell(json!({ "type": "changed" }));
        };
        set("UPDATE media SET state = ? WHERE id = ?", &"working");
        if let Err(e) = one(&app, &id, &source).await {
            tracing::warn!("{id}: {e:#}");
            set("UPDATE media SET state = 'failed', problem = ? WHERE id = ?", &"このファイルは変換できませんでした");
        }
    }
}

struct Facts {
    width: i64,
    height: i64,
    ms: i64,
    sound: bool,
}

async fn probe(file: &FilePath) -> Result<Facts> {
    let out = Command::new("ffprobe").args(["-v", "error", "-show_entries", "stream=codec_type,width,height:format=duration", "-of", "json"]).arg(file).output().await.context("ffprobe is not installed")?;
    let v: Value = serde_json::from_slice(&out.stdout)?;
    let streams = v["streams"].as_array().cloned().unwrap_or_default();
    let picture = streams.iter().find(|s| s["codec_type"] == "video").context("no picture in this file")?;
    Ok(Facts {
        width: picture["width"].as_i64().context("no width")?,
        height: picture["height"].as_i64().context("no height")?,
        ms: v["format"]["duration"].as_str().and_then(|d| d.parse::<f64>().ok()).map_or(0, |s| (s * 1000.0) as i64),
        sound: streams.iter().any(|s| s["codec_type"] == "audio"),
    })
}

/// Runs FFmpeg and reports how far it is, in percent.
async fn ffmpeg(args: &[&str], ms: i64, mut progress: impl FnMut(i64)) -> Result<()> {
    let mut child = Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-y", "-progress", "pipe:1"]).args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true).spawn().context("ffmpeg is not installed")?;
    let mut lines = BufReader::new(child.stdout.take().expect("piped")).lines();
    let mut errors = child.stderr.take().expect("piped");
    let complaint = tokio::spawn(async move { let mut s = String::new(); let _ = errors.read_to_string(&mut s).await; s });
    while let Some(l) = lines.next_line().await? {
        if let Some(us) = l.strip_prefix("out_time_us=").and_then(|v| v.parse::<i64>().ok()) && ms > 0 {
            progress((us / 10 / ms).clamp(0, 99));
        }
    }
    if !child.wait().await?.success() {
        bail!("ffmpeg: {}", complaint.await?.trim());
    }
    Ok(())
}

async fn one(app: &App, id: &str, source: &FilePath) -> Result<()> {
    let kind: String = app.db().query_row("SELECT kind FROM media WHERE id = ?", [id], |r| r.get(0))?;
    let (facts, dir) = (probe(source).await?, tempfile::tempdir()?);
    let text = |p: &FilePath| p.to_string_lossy().into_owned();
    let (input, thumb) = (text(source), text(&dir.path().join("thumb.webp")));
    let small = ["-frames:v", "1", "-vf", "scale='min(640,iw)':-2", "-c:v", "libwebp", "-quality", "82", "-f", "webp"];
    let (out, mime) = if kind == "image" {
        let out = text(&dir.path().join("out.webp"));
        ffmpeg(&["-i", &input, "-frames:v", "1", "-vf", "scale='min(3840,iw)':'min(3840,ih)':force_original_aspect_ratio=decrease", "-c:v", "libwebp", "-quality", "90", "-f", "webp", &out], 0, |_| ()).await?;
        ffmpeg(&[&["-i", &input], &small[..], &[&thumb]].concat(), 0, |_| ()).await?;
        (out, "image/webp")
    } else {
        let out = text(&dir.path().join("out.webm"));
        // at most Full HD and 30 frames a second, in either direction; a key frame every second makes seeking quick
        let filter = "scale='if(gt(iw,ih),min(1920,iw),min(1080,iw))':-2,fps='min(30,source_fps)',format=yuv420p";
        let mut args = vec!["-i", &input, "-map", "0:v:0", "-vf", filter, "-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0", "-g", "30", "-deadline", "good", "-cpu-used", "4", "-row-mt", "1", "-tile-columns", "2"];
        if facts.sound {
            args.extend(["-map", "0:a:0", "-c:a", "libopus", "-b:a", "96k"]);
        }
        args.extend(["-f", "webm", &out]);
        let mut last = 0;
        ffmpeg(&args, facts.ms, |p| {
            if p >= last + 4 {
                last = p;
                let _ = app.db().execute("UPDATE media SET progress = ? WHERE id = ?", (p, id));
                app.tell(json!({ "type": "progress", "media": id, "progress": p }));
            }
        })
        .await?;
        let middle = format!("{:.3}", facts.ms as f64 / 2500.0);
        ffmpeg(&[&["-ss", &middle, "-i", &out], &small[..], &[&thumb]].concat(), 0, |_| ()).await?;
        (out, "video/webm")
    };
    let made = probe(FilePath::new(&out)).await?;
    let size = tokio::fs::metadata(&out).await?.len() as i64;
    let (sha, thumb_sha) = (file_hash(&out).await?, file_hash(&thumb).await?);
    app.store.put(&sha, FilePath::new(&out)).await?;
    app.store.put(&thumb_sha, FilePath::new(&thumb)).await?;
    let ms = (kind == "video").then_some(if made.ms > 0 { made.ms } else { facts.ms });
    app.db().execute("UPDATE media SET state = 'ready', progress = 100, sha = ?, size = ?, mime = ?, width = ?, height = ?, ms = ?, thumb = ? WHERE id = ?", (sha, size, mime, made.width, made.height, ms, thumb_sha, id))?;
    app.tell(json!({ "type": "changed" }));
    Ok(())
}

async fn file_hash(path: &str) -> Result<String> {
    Ok(hex(&Sha256::digest(tokio::fs::read(path).await?)))
}
