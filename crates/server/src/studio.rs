//! The studio: one call for everything it shows, and a WebSocket for what changes afterwards.
use axum::Json;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocketUpgrade};
use axum::response::Response;
use serde_json::{Value, json};
use tokio::sync::broadcast::error::RecvError;

use crate::app::{Answer, App, now};
use crate::auth::{self, User};
use crate::{display, docs, media, publish};

pub async fn state(State(app): State<App>, user: User) -> Answer<Json<Value>> {
    let db = app.db();
    let emergencies: Vec<Value> = display::active_emergencies(&db)?.into_iter().map(|(e, groups, at, author)| json!({ "shown": app.hub.shown(&e.id), "emergency": e, "groups": groups, "at": at, "author": author })).collect();
    let mut q = db.prepare_cached("SELECT id, at, who, what FROM log ORDER BY id DESC LIMIT 60")?;
    let log = q.query_map([], |r| Ok(json!({ "id": r.get::<_, i64>(0)?, "at": r.get::<_, i64>(1)?, "who": r.get::<_, String>(2)?, "what": r.get::<_, String>(3)? })))?.collect::<Result<Vec<_>, _>>()?;
    Ok(Json(json!({
        "user": user, "server_time": now(), "utc_offset": publish::UTC_OFFSET,
        "groups": docs::raw(&db, "group")?, "playlists": docs::raw(&db, "playlist")?, "layouts": docs::raw(&db, "layout")?, "entries": docs::raw(&db, "entry")?,
        "media": media::list(&db)?, "devices": display::list(&app, &db)?, "releases": publish::states(&db)?, "now": display::on_air(&db)?,
        "emergencies": emergencies, "log": log,
    })))
}

pub async fn live(State(app): State<App>, upgrade: WebSocketUpgrade) -> Response {
    upgrade.max_message_size(4096).on_upgrade(move |mut socket| async move {
        // browsers cannot send a header here, so the first message is the token
        let Some(Ok(Message::Text(token))) = socket.recv().await else { return };
        if auth::user_of(&app, &token).is_err() {
            return;
        }
        let mut news = app.live.subscribe();
        if socket.send(Message::text(r#"{"type":"changed"}"#)).await.is_err() {
            return;
        }
        loop {
            tokio::select! {
                n = news.recv() => {
                    let n = match n {
                        Ok(n) => n,
                        Err(RecvError::Lagged(_)) => json!({ "type": "changed" }), // missed some: read everything again
                        Err(RecvError::Closed) => return,
                    };
                    if socket.send(Message::text(n.to_string())).await.is_err() { return }
                }
                m = socket.recv() => if !matches!(m, Some(Ok(_))) { return }
            }
        }
    })
}
