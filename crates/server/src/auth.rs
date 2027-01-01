use argon2::password_hash::{PasswordHash, SaltString};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use axum::Json;
use axum::extract::{FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::app::{Answer, App, Problem, hashed, now, random};

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Viewer,
    Editor,
    Admin,
}

#[derive(Clone, Debug, Serialize)]
pub struct User {
    pub login: String,
    pub name: String,
    pub role: Role,
}

impl User {
    pub fn must_be(&self, role: Role) -> Answer<()> {
        if self.role >= role { Ok(()) } else { Err(Problem(StatusCode::FORBIDDEN, "この操作をする権限がありません".into())) }
    }
}

pub fn bearer(parts: &Parts) -> Option<&str> {
    parts.headers.get("authorization")?.to_str().ok()?.strip_prefix("Bearer ")
}

pub fn user_of(app: &App, token: &str) -> Answer<User> {
    let found = app
        .db()
        .prepare_cached("SELECT u.login, u.name, u.role FROM sessions s JOIN users u USING (login) WHERE s.token = ? AND s.until > ?")?
        .query_row((hashed(token), now()), |r| {
            let role = match r.get::<_, String>(2)?.as_str() {
                "admin" => Role::Admin,
                "editor" => Role::Editor,
                _ => Role::Viewer,
            };
            Ok(User { login: r.get(0)?, name: r.get(1)?, role })
        })
        .optional()?;
    found.ok_or_else(|| Problem(StatusCode::UNAUTHORIZED, "ログインしてください".into()))
}

impl FromRequestParts<App> for User {
    type Rejection = Problem;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Problem> {
        user_of(app, bearer(parts).unwrap_or_default())
    }
}

pub fn hash_password(password: &str) -> String {
    let salt = SaltString::encode_b64(&rand::random::<[u8; 16]>()).expect("16 bytes are a valid salt");
    Argon2::default().hash_password(password.as_bytes(), &salt).expect("the default settings are valid").to_string()
}

#[derive(Deserialize)]
pub struct Login {
    login: String,
    password: String,
}

const TRIES: u32 = 5;
const LOCK: i64 = 60_000;

pub async fn login(State(app): State<App>, Json(l): Json<Login>) -> Answer<Json<Value>> {
    if app.failed_logins.lock().unwrap().get(&l.login).is_some_and(|f| f.0 >= TRIES && f.1 + LOCK > now()) {
        return Err(Problem(StatusCode::TOO_MANY_REQUESTS, "失敗が続いたため、1 分ほど待ってからお試しください".into()));
    }
    let known: Option<String> = app.db().query_row("SELECT password FROM users WHERE login = ?", [&l.login], |r| r.get(0)).optional()?;
    let Login { login, password } = l;
    // an unknown name takes as long as a wrong password
    let right = tokio::task::spawn_blocking(move || {
        let stored = known.unwrap_or_else(|| hash_password("nobody"));
        PasswordHash::new(&stored).is_ok_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok())
    })
    .await?;
    {
        let mut failed = app.failed_logins.lock().unwrap();
        failed.retain(|_, f| f.1 + LOCK > now());
        if right {
            failed.remove(&login);
        } else {
            let f = failed.entry(login.clone()).or_default();
            *f = (f.0 + 1, now());
        }
    }
    if !right {
        return Err(Problem(StatusCode::UNAUTHORIZED, "ユーザー名またはパスワードが違います".into()));
    }
    let (token, media_key) = (random(32), random(16));
    {
        let db = app.db();
        db.execute("DELETE FROM sessions WHERE until < ?", [now()])?;
        db.execute("INSERT INTO sessions VALUES (?, ?, ?, ?)", (hashed(&token), &login, &media_key, now() + 12 * 3600 * 1000))?;
    }
    Ok(Json(json!({ "token": token, "media_key": media_key, "user": user_of(&app, &token)? })))
}

pub async fn logout(State(app): State<App>, parts: Parts) -> Answer<()> {
    app.db().execute("DELETE FROM sessions WHERE token = ?", [hashed(bearer(&parts).unwrap_or_default())])?;
    Ok(())
}
