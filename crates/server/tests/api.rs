mod common;

use common::{PASSWORD, Server, display, picture, until};
use irodori_agent::screen;
use irodori_fleet::cable::Cable;
use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_display_shows_a_code_is_approved_and_can_be_removed() {
    let server = Server::start().await;
    let image = server.upload("ポスター.png", picture(64)).await;
    server.simple_group(&[&image]).await;
    let hash = server.publish("g").await;
    let dir = tempfile::tempdir().unwrap();
    let cable = Cable::lay("127.0.0.1:0", server.address).await.unwrap();
    let (agent, run) = display(cable.address, dir.path(), None);
    until("a code", 10, async || agent.view().borrow().code.is_some()).await;
    let code = agent.view().borrow().code.clone().unwrap();
    // neither a break in the network nor a restart of the display changes the code somebody may just be typing
    cable.pull();
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    run.abort();
    drop(agent);
    cable.plug();
    let (agent, _run) = display(cable.address, dir.path(), None);
    until("the same code", 10, async || agent.view().borrow().code.as_ref() == Some(&code)).await;
    assert_eq!(server.state().await["devices"], json!([]), "not in the list before somebody has typed the code");
    let wrong = server.call(&server.token, Method::POST, "/api/devices", json!({ "code": "XXXXXX", "name": "受付", "group": "g" })).await;
    assert_eq!(wrong.0, StatusCode::NOT_FOUND);
    let typed = format!("{} {}", code[..3].to_lowercase(), &code[3..]);
    let id = server.ok(Method::POST, "/api/devices", json!({ "code": typed, "name": "受付", "group": "g" })).await["id"].as_str().unwrap().to_owned();
    until("the programme", 10, async || agent.view().borrow().hash.as_ref() == Some(&hash)).await;
    assert_eq!(agent.view().borrow().name, "受付");

    // its own page: everything comes from the disk of the display, films with ranges
    let page = screen::serve(agent.clone(), 0).await.unwrap();
    let sha = image["sha"].as_str().unwrap();
    let part = server.http.get(format!("http://{page}/files/{sha}")).header(header::RANGE, "bytes=0-99").send().await.unwrap();
    assert_eq!((part.status(), part.headers()["content-type"].to_str().unwrap()), (StatusCode::PARTIAL_CONTENT, "image/webp"));
    assert_eq!(part.bytes().await.unwrap().len(), 100);

    server.ok(Method::PUT, &format!("/api/devices/{id}"), json!({ "name": "受付 左", "group": "g" })).await;
    until("the new name", 5, async || agent.view().borrow().name == "受付 左").await;
    server.ok(Method::POST, &format!("/api/devices/{id}/identify"), json!(null)).await;
    until("it shows its name", 5, async || agent.view().borrow().identify).await;
    server.ok(Method::DELETE, &format!("/api/devices/{id}"), json!(null)).await;
    until("a new code, and nothing left of the old life", 10, async || { let v = agent.view().borrow().clone(); v.code.is_some() && v.programme.is_none() }).await;
    assert!(std::fs::read_dir(dir.path().join("files")).unwrap().next().is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn everybody_may_only_do_their_job() {
    let server = Server::start().await;
    for (login, role) in [("hana", "viewer"), ("ken", "editor")] {
        let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_irodori-server")).args(["add-user", login, login, role]).env("IRODORI_DATA", server.dir.path()).stdin(std::process::Stdio::piped()).spawn().unwrap();
        std::io::Write::write_all(&mut c.stdin.take().unwrap(), b"long-enough-1\n").unwrap();
        assert!(c.wait().unwrap().success());
    }
    let token = async |name| server.login(name, "long-enough-1").await.1["token"].as_str().unwrap().to_owned();
    let (viewer, editor) = (token("hana").await, token("ken").await);
    let playlist = json!({ "version": 0, "body": { "name": "案内", "items": [] } });
    let group = json!({ "version": 0, "body": { "name": "本社", "site": "本社", "portrait": false, "fallback": null } });
    let alarm = json!({ "level": "notice", "title": "x", "body": "", "minutes": 1, "groups": ["g"] });
    for (who, method, path, body, expected) in [
        ("", Method::GET, "/api/state", json!(null), 401),
        ("nonsense", Method::GET, "/api/state", json!(null), 401),
        (&viewer, Method::GET, "/api/state", json!(null), 200),
        (&viewer, Method::PUT, "/api/docs/playlist/p", playlist.clone(), 403),
        (&editor, Method::PUT, "/api/docs/playlist/p", playlist, 200),
        (&editor, Method::PUT, "/api/docs/group/g", group.clone(), 403),
        (&server.token, Method::PUT, "/api/docs/group/g", group, 200),
        (&editor, Method::POST, "/api/publish", json!({ "groups": ["g"] }), 403),
        (&editor, Method::POST, "/api/emergencies", alarm.clone(), 403),
        (&server.token, Method::POST, "/api/emergencies", alarm, 200),
        (&editor, Method::POST, "/api/keys", json!({ "group": "g", "uses": 1 }), 403),
        ("", Method::GET, "/device/socket", json!(null), 400), // not even a WebSocket
    ] {
        let (status, answer) = server.call(who, method, path, body).await;
        if path == "/device/socket" {
            assert!(status.is_client_error());
        } else {
            assert_eq!(status.as_u16(), expected, "{path} {answer}");
        }
    }
    // five wrong passwords close the door for a while, also for the right one
    for _ in 0..5 {
        assert_eq!(server.login("ken", "wrong").await.0, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(server.login("ken", "long-enough-1").await.0, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(server.login("admin", PASSWORD).await.0, StatusCode::OK);
    server.ok(Method::POST, "/api/logout", json!(null)).await;
    assert_eq!(server.call(&server.token, Method::GET, "/api/state", json!(null)).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pictures_and_films_are_converted_and_protected() {
    let server = Server::start().await;
    let source = tempfile::Builder::new().suffix(".mov").tempfile().unwrap();
    let made = std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=2560x1440:r=60:d=2", "-f", "lavfi", "-i", "sine=d=2", "-c:v", "mjpeg", "-pix_fmt", "yuvj420p", "-c:a", "pcm_s16le"]).arg(source.path()).status().unwrap();
    assert!(made.success());
    let (film, image, broken) = (server.upload("工場紹介.mov", std::fs::read(source.path()).unwrap()).await, server.upload("a.png", picture(90)).await, server.upload("broken.mp4", b"this is not a film".to_vec()).await);
    assert_eq!((&film["state"], &film["kind"], &film["name"], &film["width"], &film["height"]), (&json!("ready"), &json!("video"), &json!("工場紹介"), &json!(1920), &json!(1080)));
    assert!((1900..2200).contains(&film["ms"].as_i64().unwrap()));
    assert_eq!((&image["state"], &image["width"]), (&json!("ready"), &json!(90)));
    assert_eq!((&broken["state"], broken["problem"].is_string()), (&json!("failed"), true));
    let form = reqwest::multipart::Form::new().part("file", reqwest::multipart::Part::bytes(b"x".to_vec()).file_name("run.exe"));
    assert_eq!(server.http.post(server.url("/api/media")).bearer_auth(&server.token).multipart(form).send().await.unwrap().status(), StatusCode::UNPROCESSABLE_ENTITY);

    let url = server.url(&format!("/api/files/{}", film["sha"].as_str().unwrap()));
    assert_eq!(server.http.get(format!("{url}?k=guess")).send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
    let r = server.http.get(format!("{url}?k={}", server.media_key)).header(header::RANGE, "bytes=10-19").send().await.unwrap();
    assert_eq!((r.status(), r.headers()["content-type"].to_str().unwrap()), (StatusCode::PARTIAL_CONTENT, "video/webm"));
    assert_eq!(r.headers()["content-range"], format!("bytes 10-19/{}", film["size"]));
    assert_eq!(r.bytes().await.unwrap().len(), 10);
    let past_the_end = server.http.get(format!("{url}?k={}", server.media_key)).header(header::RANGE, "bytes=999999999-").send().await.unwrap();
    assert_eq!(past_the_end.status(), StatusCode::RANGE_NOT_SATISFIABLE);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn documents_are_checked_versioned_and_kept_while_in_use() {
    let server = Server::start().await;
    let image = server.upload("a.png", picture(64)).await;
    server.simple_group(&[&image]).await;
    let put = async |path: &str, version: i64, body: Value| server.call(&server.token, Method::PUT, path, json!({ "version": version, "body": body })).await.0.as_u16();
    let list = json!({ "name": "案内", "items": [] });
    assert_eq!((put("/api/docs/playlist/p", 1, list.clone()).await, put("/api/docs/playlist/p", 1, list.clone()).await), (200, 409), "the second writer does not overwrite the first");
    assert_eq!(put("/api/docs/playlist/p", 0, list).await, 409);
    server.playlist(2, &[&image]).await;
    let zone = |x: i32, playlist: &str| json!({ "name": "l2", "width": 1920, "height": 1080, "background": "#000000", "zones": [{ "id": "z", "x": x, "y": 0, "w": 1920, "h": 1080, "kind": "playlist", "playlist": playlist }] });
    assert_eq!((put("/api/docs/layout/l2", 0, zone(10, "p")).await, put("/api/docs/layout/l2", 0, zone(0, "none")).await, put("/api/docs/layout/l2", 0, zone(0, "p")).await), (422, 422, 200));
    let entry = |days: u8, group: &str| json!({ "name": "朝", "groups": [group], "layout": "l2", "from": "2027-01-01", "until": null, "days": days, "start": 0, "end": 1440, "priority": 1, "color": "#14b8a6" });
    assert_eq!((put("/api/docs/entry/e", 0, entry(0, "g")).await, put("/api/docs/entry/e", 0, entry(127, "x")).await, put("/api/docs/entry/e", 0, entry(127, "g")).await), (422, 404, 200));
    for (path, expected) in [("/api/docs/layout/l2", 409), ("/api/docs/playlist/p", 409), ("/api/docs/group/g", 409), ("/api/docs/entry/e", 200), ("/api/docs/layout/l2", 200)] {
        assert_eq!(server.call(&server.token, Method::DELETE, path, json!(null)).await.0.as_u16(), expected, "{path}");
    }
    let media = format!("/api/media/{}", image["id"].as_str().unwrap());
    assert_eq!(server.call(&server.token, Method::DELETE, &media, json!(null)).await.0.as_u16(), 409);

    // taken out of the playlist it can be deleted, but the published programme still has its file
    let first = server.publish("g").await;
    server.playlist(3, &[]).await;
    server.ok(Method::DELETE, &media, json!(null)).await;
    assert!(server.state().await["releases"]["g"]["changed"].as_bool().unwrap());
    let file = server.url(&format!("/api/files/{}?k={}", image["sha"].as_str().unwrap(), server.media_key));
    assert_eq!(server.http.get(&file).send().await.unwrap().status(), StatusCode::OK);
    let second = server.publish("g").await;
    assert_ne!(first, second);
    let history = server.ok(Method::GET, "/api/groups/g/releases", json!(null)).await;
    server.ok(Method::POST, &format!("/api/groups/g/releases/{}", history[1]["id"]), json!(null)).await;
    assert_eq!(server.state().await["releases"]["g"]["hash"], json!(first), "back to the version before");
}
