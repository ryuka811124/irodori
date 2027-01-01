mod app;
mod auth;
mod display;
mod docs;
mod media;
mod publish;
mod seed;
mod store;
mod studio;

use std::path::PathBuf;

use anyhow::{Context, Result};
use app::App;
use axum::Router;
use axum::extract::{DefaultBodyLimit, Request};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use rust_embed::RustEmbed;
use tower_http::cors::{AllowOrigin, CorsLayer};

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct Page;

const POLICY: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'";

async fn page(request: Request) -> Response {
    let path = request.uri().path().trim_start_matches('/');
    if path.starts_with("api/") || path.starts_with("device/") {
        return StatusCode::NOT_FOUND.into_response();
    }
    match Page::get(path).or_else(|| Page::get("index.html")) {
        Some(f) => ([(header::CONTENT_TYPE, f.metadata.mimetype()), (header::CONTENT_SECURITY_POLICY, POLICY), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], f.data).into_response(),
        None => (StatusCode::NOT_FOUND, "the web part has not been built").into_response(),
    }
}

fn router(app: App) -> Router {
    // the desktop studio is a page of its own origin; browsers on other sites stay outside
    let desktop = ["tauri://localhost", "http://tauri.localhost"].map(HeaderValue::from_static);
    let cors = CorsLayer::new().allow_origin(AllowOrigin::list(desktop)).allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE]).allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE]);
    Router::new()
        .route("/api/login", post(auth::login))
        .route("/api/logout", post(auth::logout))
        .route("/api/state", get(studio::state))
        .route("/api/live", get(studio::live))
        .route("/api/docs/{kind}/{id}", put(docs::save).delete(docs::delete))
        .route("/api/media", post(media::upload).layer(DefaultBodyLimit::max(media::LARGEST)))
        .route("/api/media/{id}", put(media::rename).delete(media::delete))
        .route("/api/files/{sha}", get(media::file))
        .route("/api/publish", post(publish::publish))
        .route("/api/programmes/{hash}", get(publish::one))
        .route("/api/groups/{id}/draft", get(publish::draft))
        .route("/api/groups/{id}/releases", get(publish::history))
        .route("/api/groups/{id}/releases/{release}", post(publish::restore))
        .route("/api/devices", post(display::approve))
        .route("/api/devices/{id}", put(display::edit).delete(display::remove))
        .route("/api/devices/{id}/identify", post(display::identify))
        .route("/api/keys", post(display::new_key))
        .route("/api/emergencies", post(display::announce))
        .route("/api/emergencies/{id}", delete(display::end_announcement))
        .route("/device/register", post(display::register))
        .route("/device/approval", get(display::approval))
        .route("/device/socket", get(display::socket))
        .route("/device/programmes/{hash}", get(display::programme))
        .route("/device/files/{sha}", get(display::file))
        .route("/health", get(async || "ok"))
        .fallback(page)
        .layer(cors)
        .with_state(app)
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())).init();
    let env = |name: &str, default: &str| std::env::var(name).unwrap_or_else(|_| default.into());
    let data = PathBuf::from(env("IRODORI_DATA", "var"));
    std::fs::create_dir_all(&data)?;
    let db = rusqlite::Connection::open(data.join("irodori.db"))?;
    db.execute_batch(include_str!("schema.sql"))?;
    db.execute("UPDATE media SET state = 'failed', problem = '変換が中断されました。もう一度追加してください' WHERE state IN ('waiting', 'working')", [])?;
    if let Some((login, name, role)) = new_user() {
        let mut password = String::new();
        std::io::stdin().read_line(&mut password)?;
        add_user(&db, &login, &name, &role, password.trim())?;
        return Ok(());
    }
    if let Ok(password) = std::env::var("IRODORI_ADMIN_PASSWORD") && !db.prepare("SELECT 1 FROM users")?.exists([])? {
        add_user(&db, "admin", "管理者", "admin", &password)?;
    }
    let password = std::env::var("MINIO_PASSWORD").context("MINIO_PASSWORD is not set")?;
    let store = store::Store::connect(&env("MINIO_URL", "http://127.0.0.1:9036"), &env("MINIO_BUCKET", "irodori"), &env("MINIO_FOLDER", "files"), &env("MINIO_USER", "irodori"), &password)?;
    let (jobs, queue) = tokio::sync::mpsc::unbounded_channel();
    let app = App::new(db, store, jobs, env("IRODORI_SENDERS", "64").parse()?);
    tokio::spawn(media::convert(app.clone(), queue));
    tokio::spawn(media::sweep(app.clone()));
    tokio::spawn(display::report(app.clone()));
    if let Ok(folder) = std::env::var("IRODORI_DEMO") {
        let (app, password) = (app.clone(), std::env::var("IRODORI_DEMO_PASSWORD").context("IRODORI_DEMO_PASSWORD is not set")?);
        tokio::spawn(async move {
            if let Err(e) = seed::fill(&app, folder.as_ref(), &password).await {
                tracing::error!("demo data: {e:#}");
            }
        });
    }
    let listener = tokio::net::TcpListener::bind(env("IRODORI_ADDRESS", "127.0.0.1:8036")).await?;
    tracing::info!("listening on http://{}", listener.local_addr()?);
    axum::serve(listener, router(app)).with_graceful_shutdown(stop()).await?;
    Ok(())
}

/// `echo PASSWORD | irodori-server add-user LOGIN NAME viewer|editor|admin`
fn new_user() -> Option<(String, String, String)> {
    let mut args = std::env::args().skip(1);
    args.next().filter(|a| a == "add-user")?;
    Some((args.next()?, args.next()?, args.next()?))
}

pub fn add_user(db: &rusqlite::Connection, login: &str, name: &str, role: &str, password: &str) -> Result<()> {
    anyhow::ensure!(password.chars().count() >= 10, "the password needs at least 10 characters");
    db.execute("INSERT INTO users VALUES (?, ?, ?, ?)", (login, name, role, auth::hash_password(password)))?;
    Ok(())
}

async fn stop() {
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signals work");
    tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
    // open WebSockets would keep the server waiting for ever
    tokio::spawn(async { tokio::time::sleep(std::time::Duration::from_secs(1)).await; std::process::exit(0) });
}
