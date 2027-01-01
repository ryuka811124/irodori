//! The part of a display that talks to the server, keeps the cache and decides what is on the screen.
//! The player window, the headless program and the simulated fleet all run this same code.
pub mod cache;
pub mod screen;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use cache::Cache;
use futures_util::{SinkExt, StreamExt};
use irodori_core::protocol::{FromDisplay, FromServer, Status};
use irodori_core::schedule::{self, Now};
use irodori_core::sync::{self, Clock};
use irodori_core::{Emergency, Programme};
use reqwest::{StatusCode, header};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::sync::watch;
use tokio::time::{Instant, MissedTickBehavior, interval, sleep, timeout};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

#[derive(Clone, Debug)]
pub struct Config {
    /// For example `http://signage.example:8036`.
    pub server: String,
    pub dir: PathBuf,
    /// Registers without a code on the screen; for setting up many displays at once.
    pub key: Option<String>,
    pub name: Option<String>,
    pub width: u32,
    pub height: u32,
    pub timing: Timing,
}

#[derive(Clone, Debug)]
pub struct Timing {
    pub ping: Duration,
    /// A connection that stays silent for this long is dead, even if nobody has said so.
    pub silence: Duration,
    pub retry: Duration,
    pub retry_cap: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self { ping: Duration::from_secs(5), silence: Duration::from_secs(15), retry: Duration::from_millis(500), retry_cap: Duration::from_secs(30) }
    }
}

/// What the page on the screen needs to know.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct View {
    /// Shown until somebody types this code in the studio.
    pub code: Option<String>,
    pub name: String,
    pub online: bool,
    pub hash: Option<String>,
    pub programme: Option<Arc<Programme>>,
    pub now: Option<Now>,
    pub clock_offset: i64,
    pub emergencies: Vec<Emergency>,
    pub identify: bool,
    pub next: Option<String>,
    pub done: u64,
    pub total: u64,
    pub problem: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Identity {
    token: String,
    name: String,
}

/// The answer to a registration, kept until somebody has approved it.
#[derive(Serialize, Deserialize)]
struct Waiting {
    token: String,
    name: Option<String>,
    code: Option<String>,
}

pub struct Agent {
    config: Config,
    http: reqwest::Client,
    cache: Mutex<Cache>,
    view: watch::Sender<View>,
    want: watch::Sender<Option<String>>,
    clock: Mutex<Clock>,
}

enum End {
    Lost(anyhow::Error),
    /// The server does not know this display any more.
    Removed,
}

impl Agent {
    pub fn new(config: Config) -> Result<Arc<Self>> {
        let cache = Cache::open(&config.dir).with_context(|| format!("cannot use {}", config.dir.display()))?;
        let view = View {
            name: cache.read_json::<Identity>("display.json").map(|i| i.name).unwrap_or_default(),
            hash: cache.active().map(Programme::hash),
            programme: cache.active().cloned().map(Arc::new),
            emergencies: cache.read_json("emergencies.json").unwrap_or_default(),
            ..Default::default()
        };
        let http = reqwest::Client::builder().connect_timeout(Duration::from_secs(5)).read_timeout(config.timing.silence).build()?;
        Ok(Arc::new(Self { config, http, cache: Mutex::new(cache), view: watch::Sender::new(view), want: watch::Sender::new(None), clock: Mutex::default() }))
    }

    pub fn view(&self) -> watch::Receiver<View> {
        self.view.subscribe()
    }

    /// Works until it is dropped. Nothing that goes wrong on the network ends it or empties the screen.
    pub async fn run(self: Arc<Self>) {
        tokio::join!(self.stay_connected(), self.stay_current(), self.keep_time(), self.check_cache());
    }

    fn time(&self) -> i64 {
        chrono::Utc::now().timestamp_millis() + self.clock.lock().unwrap().offset()
    }

    fn change(&self, f: impl FnOnce(&mut View)) {
        self.view.send_if_modified(|v| {
            let before = v.clone();
            f(v);
            *v != before
        });
    }

    /// The schedule and the end of announcements depend only on the clock.
    async fn keep_time(&self) {
        let mut tick = interval(Duration::from_millis(250));
        loop {
            tick.tick().await;
            let at = self.time();
            self.change(|v| {
                v.now = v.programme.as_ref().map(|p| schedule::now(p, at));
                v.emergencies.retain(|e| e.until > at);
            });
        }
    }

    async fn check_cache(&self) {
        loop {
            let bad = self.cache.lock().unwrap().check();
            match bad {
                Ok(b) if !b.is_empty() => {
                    tracing::warn!("{} damaged files were dropped", b.len());
                    self.want.send_modify(|_| ()); // fetch them again
                }
                Err(e) => tracing::warn!("cache check: {e}"),
                _ => {}
            }
            sleep(Duration::from_secs(6 * 3600)).await;
        }
    }

    // ── connection ──
    async fn stay_connected(&self) {
        let mut failures = 0;
        loop {
            let started = Instant::now();
            let end = match self.identity().await {
                Ok(me) => self.talk(&me).await,
                Err(e) => End::Lost(e),
            };
            self.change(|v| v.online = false);
            match end {
                End::Removed => {
                    tracing::info!("this display was removed; registering again");
                    if let Err(e) = self.cache.lock().unwrap().forget() {
                        tracing::warn!("{e}");
                    }
                    self.want.send_replace(None);
                    self.view.send_replace(View::default());
                    failures = 0;
                }
                End::Lost(e) => {
                    tracing::debug!("no connection: {e:#}");
                    if started.elapsed() > self.config.timing.retry_cap {
                        failures = 0;
                    }
                }
            }
            sleep(sync::backoff(failures, self.config.timing.retry, self.config.timing.retry_cap, rand::random())).await;
            failures += 1;
        }
    }

    async fn talk(&self, me: &Identity) -> End {
        match self.converse(me).await {
            Ok(end) => end,
            Err(e) => End::Lost(e),
        }
    }

    async fn converse(&self, me: &Identity) -> Result<End> {
        let t = &self.config.timing;
        let mut request = format!("{}/device/socket", self.config.server.replacen("http", "ws", 1)).into_client_request()?;
        request.headers_mut().insert("authorization", format!("Bearer {}", me.token).parse()?);
        let (mut socket, _) = match timeout(Duration::from_secs(10), connect_async(request)).await? {
            Err(WsError::Http(r)) if r.status() == StatusCode::GONE => return Ok(End::Removed),
            other => other?,
        };
        let hello = FromDisplay::Hello { version: env!("CARGO_PKG_VERSION").into(), active: self.view.borrow().hash.clone(), width: self.config.width, height: self.config.height };
        socket.send(say(&hello)).await?;

        let mut ping = interval(t.ping);
        ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut view = self.view();
        let mut told = None;
        let mut heard = Instant::now();
        loop {
            tokio::select! {
                message = socket.next() => {
                    heard = Instant::now();
                    match message.context("the server closed the connection")?? {
                        Message::Text(text) => match serde_json::from_str(&text)? {
                            FromServer::Want { name, programme, emergencies } => {
                                self.change(|v| (v.name, v.online) = (name.clone(), true));
                                if name != me.name {
                                    self.cache.lock().unwrap().write_json("display.json", &Identity { name, ..me.clone() })?;
                                }
                                self.announce(emergencies)?;
                                let shown: Vec<String> = self.view.borrow().emergencies.iter().map(|e| e.id.clone()).collect();
                                for emergency in shown {
                                    socket.send(say(&FromDisplay::Shown { emergency })).await?;
                                }
                                self.want.send_if_modified(|w| std::mem::replace(w, programme.clone()) != programme);
                            }
                            FromServer::Pong { sent, server } => {
                                self.clock.lock().unwrap().add(sent, server, chrono::Utc::now().timestamp_millis());
                                self.change(|v| v.clock_offset = self.clock.lock().unwrap().offset());
                            }
                            FromServer::Identify => {
                                self.change(|v| v.identify = true);
                                let view = self.view.clone();
                                tokio::spawn(async move { sleep(Duration::from_secs(6)).await; view.send_modify(|v| v.identify = false) });
                            }
                        },
                        Message::Close(_) => bail!("the server closed the connection"),
                        _ => {}
                    }
                }
                _ = ping.tick() => {
                    if heard.elapsed() > t.silence {
                        bail!("nothing heard for {} s", heard.elapsed().as_secs());
                    }
                    socket.send(say(&FromDisplay::Ping { sent: chrono::Utc::now().timestamp_millis() })).await?;
                }
                changed = view.changed() => {
                    changed?;
                    let status = self.status(&view.borrow_and_update());
                    if told.as_ref() != Some(&status) {
                        socket.send(say(&FromDisplay::Status(status.clone()))).await?;
                        told = Some(status);
                        sleep(Duration::from_millis(100)).await; // progress of a download: a few messages, not thousands
                    }
                }
            }
        }
    }

    fn status(&self, v: &View) -> Status {
        Status { active: v.hash.clone(), next: v.next.clone(), done: v.done, total: v.total, cache: self.cache.lock().unwrap().bytes(), clock_offset: v.clock_offset, problem: v.problem.clone() }
    }

    fn announce(&self, emergencies: Vec<Emergency>) -> Result<()> {
        self.cache.lock().unwrap().write_json("emergencies.json", &emergencies)?;
        let at = self.time();
        self.change(|v| v.emergencies = emergencies.into_iter().filter(|e| e.until > at).collect());
        Ok(())
    }

    // ── registration ──
    async fn identity(&self) -> Result<Identity> {
        if let Some(me) = self.cache.lock().unwrap().read_json("display.json") {
            return Ok(me);
        }
        let waiting = self.cache.lock().unwrap().read_json::<Waiting>("waiting.json");
        let waiting = match waiting {
            Some(w) => w,
            None => {
                let size = serde_json::json!({ "width": self.config.width, "height": self.config.height, "name": self.config.name, "key": self.config.key });
                let w: Waiting = self.http.post(format!("{}/device/register", self.config.server)).json(&size).send().await?.error_for_status()?.json().await?;
                self.cache.lock().unwrap().write_json("waiting.json", &w)?;
                w
            }
        };
        let name = match &waiting.name {
            Some(name) => name.clone(),
            None => {
                self.change(|v| v.code = waiting.code.clone());
                self.wait_for_approval(&waiting.token).await?
            }
        };
        let me = Identity { token: waiting.token, name };
        let cache = self.cache.lock().unwrap();
        cache.write_json("display.json", &me)?;
        cache.remove("waiting.json")?;
        drop(cache);
        self.change(|v| v.code = None);
        Ok(me)
    }

    /// The code stays on the screen whatever happens to the network: somebody may just be typing it.
    async fn wait_for_approval(&self, token: &str) -> Result<String> {
        #[derive(Deserialize)]
        struct Answer {
            name: Option<String>,
        }
        loop {
            let request = self.http.get(format!("{}/device/approval", self.config.server)).bearer_auth(token).send();
            if let Ok(answer) = request.await {
                if answer.status() == StatusCode::GONE {
                    self.cache.lock().unwrap().remove("waiting.json")?;
                    bail!("the code has expired");
                }
                if let Ok(Answer { name: Some(name) }) = answer.json().await {
                    return Ok(name);
                }
            }
            sleep(Duration::from_secs(1)).await;
        }
    }

    // ── programme ──
    /// Follows the wanted programme. A newer one interrupts the fetching of the one before.
    async fn stay_current(&self) {
        let mut want = self.want.subscribe();
        loop {
            let wanted = want.borrow_and_update().clone();
            let work = async {
                let Some(hash) = wanted else { return std::future::pending().await };
                let mut failures = 0;
                while let Err(e) = self.fetch(&hash).await {
                    tracing::debug!("{hash:.8}: {e:#}");
                    self.change(|v| v.problem = Some(format!("{e:#}")).filter(|_| failures > 2));
                    sleep(sync::backoff(failures, self.config.timing.retry, self.config.timing.retry_cap, rand::random())).await;
                    failures += 1;
                }
                self.change(|v| (v.next, v.done, v.total, v.problem) = (None, 0, 0, None));
                std::future::pending().await
            };
            tokio::select! { () = work => {}, r = want.changed() => if r.is_err() { return } }
        }
    }

    async fn fetch(&self, hash: &str) -> Result<()> {
        let holes = {
            let mut cache = self.cache.lock().unwrap();
            if cache.active().map(Programme::hash).as_deref() == Some(hash) && !cache.holes() {
                return Ok(cache.clean()?);
            }
            cache.holes() && cache.active().map(Programme::hash).as_deref() == Some(hash)
        };
        let staged = self.cache.lock().unwrap().next().filter(|p| p.hash() == hash).cloned();
        let next = match staged {
            Some(p) => p,
            None => {
                let p: Programme = self.get(&format!("/device/programmes/{hash}"), 0).await?.json().await?;
                if p.hash() != hash {
                    bail!("the programme arrived damaged");
                }
                self.cache.lock().unwrap().stage(p.clone())?;
                p
            }
        };
        let plan = sync::plan(&next, self.cache.lock().unwrap().files());
        let total: u64 = next.files.values().map(|f| f.size).sum();
        let mut done = total - plan.bytes;
        self.change(|v| (v.next, v.done, v.total) = (Some(hash.into()), done, total));
        for (sha, size) in plan.fetch {
            self.download(&sha, size, done).await?;
            done += size;
        }
        self.cache.lock().unwrap().activate()?;
        tracing::info!("now showing {hash:.8}{}", if holes { " (repaired)" } else { "" });
        self.change(|v| (v.hash, v.programme) = (Some(hash.into()), Some(Arc::new(next))));
        Ok(())
    }

    /// Continues where the last attempt stopped.
    async fn download(&self, sha: &str, size: u64, before: u64) -> Result<()> {
        let path = self.cache.lock().unwrap().partial(sha);
        let mut have = tokio::fs::metadata(&path).await.map_or(0, |m| m.len());
        if have > size {
            tokio::fs::remove_file(&path).await?;
            have = 0;
        }
        if have < size {
            let answer = self.get(&format!("/device/files/{sha}"), have).await?;
            let go_on = answer.status() == StatusCode::PARTIAL_CONTENT;
            if !go_on {
                have = 0;
            }
            let mut file = tokio::fs::OpenOptions::new().create(true).write(true).append(go_on).truncate(!go_on).open(&path).await?;
            let mut body = answer.bytes_stream();
            let result: Result<()> = async {
                while let Some(part) = body.next().await {
                    let part = part?;
                    file.write_all(&part).await?;
                    have += part.len() as u64;
                    self.change(|v| v.done = before + have);
                }
                Ok(())
            }
            .await;
            file.flush().await?; // keep what has arrived, also when the rest did not
            result?;
        }
        if have != size {
            bail!("{sha:.8}: {have} of {size} bytes");
        }
        if !self.cache.lock().unwrap().accept(sha)? {
            bail!("{sha:.8} arrived damaged");
        }
        Ok(())
    }

    async fn get(&self, path: &str, from: u64) -> Result<reqwest::Response> {
        let token = self.cache.lock().unwrap().read_json::<Identity>("display.json").context("not registered")?.token;
        let mut request = self.http.get(format!("{}{path}", self.config.server)).bearer_auth(token);
        if from > 0 {
            request = request.header(header::RANGE, format!("bytes={from}-"));
        }
        let answer = request.send().await?;
        if answer.status() == StatusCode::SERVICE_UNAVAILABLE {
            // too many displays are fetching at this moment
            let wait = answer.headers().get(header::RETRY_AFTER).and_then(|h| h.to_str().ok()?.parse().ok()).unwrap_or(2.0);
            sleep(Duration::from_secs_f64(wait * (0.5 + rand::random::<f64>()))).await;
            bail!("the server is busy");
        }
        Ok(answer.error_for_status()?)
    }

    pub fn file(&self, sha: &str) -> Option<(PathBuf, String)> {
        let cache = self.cache.lock().unwrap();
        let mime = cache.active().and_then(|p| p.files.get(sha)).map(|f| f.mime.clone())?;
        Some((cache.path(sha)?, mime))
    }
}

fn say(m: &FromDisplay) -> Message {
    Message::text(serde_json::to_string(m).expect("messages are always valid JSON"))
}
