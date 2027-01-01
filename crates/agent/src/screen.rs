//! A small web server for the page on the screen. It listens on this computer only and never needs the network:
//! page, pictures and films all come from the disk of the display.
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Result;
use axum::Router;
use axum::extract::{Path, Request, State};
use axum::http::{StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use futures_util::StreamExt;
use rust_embed::RustEmbed;
use tokio_stream::wrappers::WatchStream;
use tower::ServiceExt;
use tower_http::services::ServeFile;

use crate::Agent;

#[derive(RustEmbed)]
#[folder = "../../web/dist-screen"]
struct Page;

/// Port 0 takes any free one; the address in use is returned.
pub async fn serve(agent: Arc<Agent>, port: u16) -> Result<SocketAddr> {
    let app = Router::new().route("/view", get(view)).route("/files/{sha}", get(file)).fallback(page).with_state(agent);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move { axum::serve(listener, app).await });
    Ok(address)
}

async fn view(State(agent): State<Arc<Agent>>) -> impl IntoResponse {
    let events = WatchStream::new(agent.view()).map(|v| Ok::<_, Infallible>(Event::default().json_data(v).expect("a view is always valid JSON")));
    Sse::new(events).keep_alive(KeepAlive::default())
}

async fn file(State(agent): State<Arc<Agent>>, Path(sha): Path<String>, request: Request) -> Response {
    let Some((path, mime)) = agent.file(&sha) else { return StatusCode::NOT_FOUND.into_response() };
    let Ok(mime) = mime.parse() else { return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response() };
    ServeFile::new_with_mime(path, &mime).oneshot(request).await.into_response()
}

async fn page(request: Request) -> Response {
    let path = request.uri().path().trim_start_matches('/');
    match Page::get(if path.is_empty() { "screen.html" } else { path }) {
        Some(f) => ([(header::CONTENT_TYPE, f.metadata.mimetype().to_owned())], f.data).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
