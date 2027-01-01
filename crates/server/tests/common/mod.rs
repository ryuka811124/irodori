//! Starts the real server against a real MinIO. `scripts/check.sh` provides the storage.
#![allow(dead_code)]
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use irodori_agent::{Agent, Config, Timing};
use reqwest::{Client, Method, StatusCode};
use serde_json::{Value, json};
use std::sync::Arc;

pub const PASSWORD: &str = "test-password-1";

pub struct Server {
    child: Child,
    pub address: SocketAddr,
    pub dir: tempfile::TempDir,
    pub http: Client,
    pub token: String,
    pub media_key: String,
}

impl Server {
    pub async fn start() -> Self {
        let address = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut s = Self { child: launch(dir.path(), address), address, dir, http: Client::new(), token: String::new(), media_key: String::new() };
        s.ready().await;
        let (_, login) = s.login("admin", PASSWORD).await;
        (s.token, s.media_key) = (login["token"].as_str().unwrap().into(), login["media_key"].as_str().unwrap().into());
        s
    }
    async fn ready(&self) {
        until("the server answers", 20, async || self.http.get(self.url("/health")).send().await.is_ok()).await;
    }
    /// Like a power failure: no chance to finish anything.
    pub fn kill(&mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }
    pub async fn restart(&mut self) {
        self.child = launch(self.dir.path(), self.address);
        self.ready().await;
    }
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }
    pub async fn login(&self, name: &str, password: &str) -> (StatusCode, Value) {
        let r = self.http.post(self.url("/api/login")).json(&json!({ "login": name, "password": password })).send().await.unwrap();
        (r.status(), r.json().await.unwrap())
    }
    pub async fn call(&self, token: &str, method: Method, path: &str, body: Value) -> (StatusCode, Value) {
        let r = self.http.request(method, self.url(path)).bearer_auth(token).json(&body).send().await.unwrap();
        (r.status(), r.json().await.unwrap_or_default())
    }
    pub async fn ok(&self, method: Method, path: &str, body: Value) -> Value {
        let (status, answer) = self.call(&self.token, method, path, body).await;
        assert!(status.is_success(), "{path}: {status} {answer}");
        answer
    }
    pub async fn state(&self) -> Value {
        self.ok(Method::GET, "/api/state", Value::Null).await
    }
    pub async fn save(&self, kind: &str, id: &str, version: i64, body: Value) {
        self.ok(Method::PUT, &format!("/api/docs/{kind}/{id}"), json!({ "version": version, "body": body })).await;
    }
    pub async fn publish(&self, group: &str) -> String {
        self.ok(Method::POST, "/api/publish", json!({ "groups": [group] })).await;
        self.state().await["releases"][group]["hash"].as_str().unwrap().into()
    }
    /// Uploads a file and waits for FFmpeg. Returns the line of the media list.
    pub async fn upload(&self, name: &str, data: Vec<u8>) -> Value {
        let part = reqwest::multipart::Part::bytes(data).file_name(name.to_owned());
        let r = self.http.post(self.url("/api/media")).bearer_auth(&self.token).multipart(reqwest::multipart::Form::new().part("file", part)).send().await.unwrap();
        assert!(r.status().is_success(), "{}", r.text().await.unwrap());
        let id = r.json::<Value>().await.unwrap()["ids"][0].clone();
        for _ in 0..600 {
            let m = self.state().await["media"].as_array().unwrap().iter().find(|m| m["id"] == id).unwrap().clone();
            if m["state"] == "ready" || m["state"] == "failed" {
                return m;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("{name} was never converted");
    }
    /// A group `g` that shows the playlist `p` all day.
    pub async fn simple_group(&self, media: &[&Value]) {
        self.playlist(0, media).await;
        let zone = json!({ "id": "z", "x": 0, "y": 0, "w": 1920, "h": 1080, "kind": "playlist", "playlist": "p" });
        self.save("layout", "l", 0, json!({ "name": "全面", "width": 1920, "height": 1080, "background": "#000000", "zones": [zone] })).await;
        self.save("group", "g", 0, json!({ "name": "本社", "site": "本社", "portrait": false, "fallback": "l" })).await;
    }
    pub async fn playlist(&self, version: i64, media: &[&Value]) {
        let items: Vec<Value> = media.iter().map(|m| json!({ "media": m["id"], "ms": 5000, "fit": "cover" })).collect();
        self.save("playlist", "p", version, json!({ "name": "案内", "items": items })).await;
    }
    pub async fn key(&self, uses: usize) -> String {
        self.ok(Method::POST, "/api/keys", json!({ "group": "g", "uses": uses })).await["key"].as_str().unwrap().into()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn launch(dir: &Path, address: SocketAddr) -> Child {
    Command::new(env!("CARGO_BIN_EXE_irodori-server"))
        .env("IRODORI_DATA", dir).env("IRODORI_ADDRESS", address.to_string()).env("IRODORI_ADMIN_PASSWORD", PASSWORD).env("MINIO_FOLDER", dir.file_name().unwrap()).env("RUST_LOG", "warn")
        .stdout(Stdio::null()).stderr(Stdio::inherit()).spawn().unwrap()
}

/// Times for tests: a dead line is noticed after 1.5 seconds instead of 15.
pub fn quick() -> Timing {
    Timing { ping: Duration::from_millis(400), silence: Duration::from_millis(1500), retry: Duration::from_millis(50), retry_cap: Duration::from_millis(800) }
}

pub fn display(server: SocketAddr, dir: &Path, key: Option<String>) -> (Arc<Agent>, tokio::task::JoinHandle<()>) {
    let agent = Agent::new(Config { server: format!("http://{server}"), dir: dir.into(), key, name: None, width: 1920, height: 1080, timing: quick() }).unwrap();
    (agent.clone(), tokio::spawn(agent.run()))
}

pub async fn until(what: &str, seconds: u64, mut done: impl AsyncFnMut() -> bool) -> Duration {
    let start = Instant::now();
    while !done().await {
        assert!(start.elapsed() < Duration::from_secs(seconds), "waited {seconds} s in vain: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    start.elapsed()
}

/// A picture of noise: it does not compress, so its size is predictable.
pub fn picture(side: usize) -> Vec<u8> {
    let mut ppm = format!("P6 {side} {side} 255\n").into_bytes();
    let mut x = 0x9e37_79b9_u32 ^ rand::random::<u32>();
    ppm.extend((0..side * side * 3).map(|_| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x as u8 }));
    let out = tempfile::Builder::new().suffix(".png").tempfile().unwrap();
    let mut source = tempfile::NamedTempFile::new().unwrap();
    std::io::Write::write_all(&mut source, &ppm).unwrap();
    assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "ppm_pipe", "-i"]).arg(source.path()).arg(out.path()).status().unwrap().success());
    std::fs::read(out.path()).unwrap()
}
