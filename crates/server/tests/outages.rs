//! What happens to the screens when the network, the server or a disk fails.
mod common;

use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use common::{Server, display, picture, quick, until};
use irodori_fleet::{Batch, Fleet, cable::Cable};
use reqwest::Method;
use serde_json::json;
use tokio::time::sleep;

/// 300 displays, each with its own folder and connection, behind one cable.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn three_hundred_displays_follow_keep_playing_and_catch_up() {
    const N: usize = 300;
    let server = Server::start().await;
    let (a, b) = (server.upload("a.png", picture(120)).await, server.upload("b.png", picture(120)).await);
    server.simple_group(&[&a]).await;
    let first = server.publish("g").await;
    let cable = Cable::lay("127.0.0.1:0", server.address).await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let batch = Batch { key: server.key(N).await, name: "画面".into(), count: N, width: 1920, height: 1080 };
    let start = std::time::Instant::now();
    let fleet = Fleet::start(&format!("http://{}", cable.address), dir.path(), &[batch], &quick()).unwrap();
    until("all show the first programme", 60, async || fleet.count(&first) == (N, N)).await;
    println!("{N} new displays registered and showing: {:.1?}", start.elapsed());

    // a change reaches everybody, and nobody fetches the picture that is already in the cache
    let before = cable.carried.load(Relaxed);
    server.playlist(1, &[&a, &b]).await;
    sleep(Duration::from_millis(600)).await;
    assert_eq!(fleet.count(&first).1, N, "edits stay in the studio until they are published");
    let second = server.publish("g").await;
    let t = until("all show the second programme", 60, async || fleet.count(&second).1 == N).await;
    let each = (cable.carried.load(Relaxed) - before) / N as u64;
    println!("update of {N} displays: {t:.1?}, {each} bytes each");
    assert!(each < b["size"].as_u64().unwrap() + 20_000, "{each} bytes for a file of {}", b["size"]);

    // the cable is pulled; three more changes happen meanwhile
    cable.pull();
    until("all notice", 20, async || fleet.count(&second).0 == 0).await;
    for (version, list) in [(2, vec![&b]), (3, vec![&a]), (4, vec![&b, &a])] {
        server.playlist(version, &list).await;
        server.publish("g").await;
    }
    sleep(Duration::from_secs(1)).await;
    assert_eq!(fleet.count(&second), (0, N), "all keep their programme");
    for agent in &fleet.agents {
        let (view, p) = (agent.view().borrow().clone(), agent.view().borrow().programme.clone().unwrap());
        assert!(p.files.keys().all(|f| agent.file(f).is_some_and(|(path, _)| path.exists())), "every file is on the disk");
        assert_eq!(view.now.unwrap().layout.as_deref(), Some("l"));
    }
    let last = server.state().await["releases"]["g"]["hash"].as_str().unwrap().to_owned();
    cable.plug();
    let t = until("all catch up", 60, async || fleet.count(&last) == (N, N)).await;
    println!("{N} displays back and up to date: {t:.1?}");
    until("the studio sees it", 10, async || server.state().await["devices"].as_array().unwrap().iter().filter(|d| d["online"] == true && d["status"]["active"] == *last).count() == N).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_download_goes_on_where_the_cable_was_pulled() {
    let server = Server::start().await;
    let (small, large) = (server.upload("small.png", picture(64)).await, server.upload("large.png", picture(1200)).await);
    let size = large["size"].as_u64().unwrap();
    server.simple_group(&[&small]).await;
    let old = server.publish("g").await;
    let cable = Cable::lay("127.0.0.1:0", server.address).await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (agent, _run) = display(cable.address, dir.path(), Some(server.key(1).await));
    let showing = |hash: &str| agent.view().borrow().hash.as_deref() == Some(hash);
    until("the old programme", 20, async || showing(&old)).await;

    cable.speed.store(size / 4, Relaxed); // the large file takes about four seconds
    let before = cable.carried.load(Relaxed);
    server.playlist(1, &[&small, &large]).await;
    let new = server.publish("g").await;
    for part in [3, 2] {
        until("a part has arrived", 20, async || agent.view().borrow().done > size / part).await;
        cable.pull();
        sleep(Duration::from_millis(1700)).await;
        assert!(showing(&old), "a half programme is never shown");
        cable.plug();
    }
    until("the new programme", 30, async || showing(&new)).await;
    let carried = cable.carried.load(Relaxed) - before;
    println!("file of {size} bytes, two interruptions, {carried} bytes carried");
    assert!(carried < size + size / 10, "{carried} bytes for a file of {size}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn displays_survive_a_crash_of_the_server_and_their_own() {
    let mut server = Server::start().await;
    let picture = server.upload("a.png", picture(64)).await;
    server.simple_group(&[&picture]).await;
    let hash = server.publish("g").await;
    let dir = tempfile::tempdir().unwrap();
    let (agent, run) = display(server.address, dir.path(), Some(server.key(1).await));
    until("the programme", 20, async || agent.view().borrow().hash.as_ref() == Some(&hash)).await;

    server.kill();
    until("the display notices", 10, async || !agent.view().borrow().online).await;
    run.abort(); // the display loses power too, and starts while there is still no server
    drop(agent);
    let (agent, _run) = display(server.address, dir.path(), None);
    until("it plays from its cache", 5, async || agent.view().borrow().now.as_ref().is_some_and(|n| n.layout.as_deref() == Some("l"))).await;
    assert!(!agent.view().borrow().online);

    server.restart().await;
    until("connected again", 10, async || agent.view().borrow().online).await;
    let state = server.state().await;
    assert_eq!((state["devices"].as_array().unwrap().len(), &state["devices"][0]["status"]["active"]), (1, &json!(hash)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_damaged_file_is_found_and_fetched_again() {
    let server = Server::start().await;
    let picture = server.upload("a.png", picture(64)).await;
    server.simple_group(&[&picture]).await;
    server.publish("g").await;
    let dir = tempfile::tempdir().unwrap();
    let (agent, run) = display(server.address, dir.path(), Some(server.key(1).await));
    let sha = picture["sha"].as_str().unwrap();
    until("the file", 20, async || agent.file(sha).is_some()).await;
    run.abort();
    drop(agent);
    let path = dir.path().join("files").join(sha);
    let good = std::fs::read(&path).unwrap();
    let mut bad = good.clone();
    bad[good.len() / 2] ^= 1; // one bit
    std::fs::write(&path, &bad).unwrap();
    let (_agent, _run) = display(server.address, dir.path(), None);
    until("the file is whole again", 20, async || std::fs::read(&path).is_ok_and(|now| now == good)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn announcements_arrive_at_once_survive_a_restart_and_end_without_the_network() {
    let server = Server::start().await;
    let picture = server.upload("a.png", picture(64)).await;
    server.simple_group(&[&picture]).await;
    server.publish("g").await;
    let cable = Cable::lay("127.0.0.1:0", server.address).await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (agent, run) = display(cable.address, dir.path(), Some(server.key(1).await));
    until("connected", 20, async || agent.view().borrow().online).await;
    let text = json!({ "level": "critical", "title": "地震", "body": "落ち着いて行動してください", "minutes": 1, "groups": ["g"] });
    let id = server.ok(Method::POST, "/api/emergencies", text.clone()).await["id"].clone();
    let t = until("on the screen", 2, async || !agent.view().borrow().emergencies.is_empty()).await;
    println!("announcement on the screen after {t:.0?}");
    until("the studio counts it", 5, async || server.state().await["emergencies"][0]["shown"] == 1).await;
    server.ok(Method::DELETE, &format!("/api/emergencies/{}", id.as_str().unwrap()), json!(null)).await;
    until("taken down", 2, async || agent.view().borrow().emergencies.is_empty()).await;

    server.ok(Method::POST, "/api/emergencies", text).await;
    until("on the screen", 2, async || !agent.view().borrow().emergencies.is_empty()).await;
    cable.pull();
    run.abort();
    drop(agent);
    // the announcement would last a minute; move its end close, as if the minute were nearly over
    let file = dir.path().join("emergencies.json");
    let mut saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    saved[0]["until"] = json!(chrono::Utc::now().timestamp_millis() + 1500);
    std::fs::write(&file, saved.to_string()).unwrap();
    let (agent, _run) = display(cable.address, dir.path(), None);
    assert_eq!(agent.view().borrow().emergencies.len(), 1, "still there after a restart without network");
    until("it ends by itself", 5, async || agent.view().borrow().emergencies.is_empty()).await;
    assert!(!agent.view().borrow().online);
}
