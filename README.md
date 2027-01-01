# Irodori（彩り）

Digital signage for a company with many screens: one studio decides what every screen shows and when,
and the screens keep playing when the network, or the server itself, is gone.

![Monitor: what is on the screens at this moment](docs/monitor.jpg)

Each dot is a display. Publishing sends nothing but "this is the version you should have"; every display compares it with its own
disk, fetches only the files it does not have yet, checks them, and switches in one step.

## What it does

- **Media**: images and videos, converted by FFmpeg into a form that every screen can play (WebP, VP9)
- **Playlists** on a timeline: drag pictures in, change their order, pull an edge to show one longer
- **Layouts**: divide a screen into areas with playlists, texts, a news line and a clock; edges snap to each other
- **Schedule** on a weekly calendar, with date ranges, weekdays, priorities and a look at any moment in advance
- **Groups**: a change reaches the screens only when it is published to a group; every version can be restored
- **Monitor**: live previews, and the state of every display (up to date, fetching, older version, disconnected)
- **Emergency announcements** in front of everything else, which also end on time without a network
- **Roles**: viewer, editor, administrator; new displays show a code that has to be entered in the studio

![Layout editor](docs/layout.jpg)

## How it works

```
Studio (Svelte) ── HTTP, WebSocket ──► Server (Rust, axum) ──► SQLite     documents, versions, displays
 browser, phone or Tauri window              │      └─ FFmpeg ─► MinIO    images and videos by SHA-256
                                             │ WebSocket: what should be shown
                                             ▼ HTTP: programmes and files, with Range
                                     Player (Rust agent + Tauri window) ──► its own disk
```

| Folder | |
|---|---|
| [`crates/core`](crates/core/src) | programme, schedule, playlist position, what to fetch, when to try again. No input or output, so all of it can be tested |
| [`crates/agent`](crates/agent/src) | the program on a display: connection, downloads, cache |
| [`crates/server`](crates/server/src) | accounts, documents, conversion, publishing, sockets |
| [`crates/fleet`](crates/fleet/src) | hundreds of displays in one process, and a network cable that can be pulled |
| [`web`](web/src) | the studio, and the page on the displays. Both draw screens with the same component, so a preview is what will be shown |
| [`desktop`](desktop) | the studio and the player as Tauri programs |

### Synchronisation

1. **State, not commands.** The server says which version a display should have. A lost or repeated message changes nothing.
2. **Files have the name of their content.** A programme is a list of SHA-256 names. What is on the disk already is not sent again, and an interrupted download goes on where it stopped.
3. **One rename switches over.** Before it the old programme is complete, after it the new one. A test lets the power fail at each of the 14 disk operations.
4. **The clock decides.** Schedule and playlist position are computed from the time of day, corrected to the server's clock. That needs no connection, and screens in the same group show the same picture at the same time.
5. **No stampede.** Displays return after a random, growing delay, and the server limits simultaneous downloads.

![A display without network goes on playing](docs/outage.jpg)

Measured with 300 simulated displays on one desktop computer, server and storage in containers:

| | |
|---|---|
| a small change is on all 300 displays | 0.8 s |
| an announcement is on all 300 displays | 0.2 s |
| all 300 are back after the server was away for 20 s | 29 s, spread on purpose (the longest delay is 30 s) |

## Start

Needs Docker with Compose, and about 2 GB of disk. MinIO is built from source, which takes some minutes the first time.

```bash
scripts/setup.sh           # once: writes .env with new passwords for this computer
docker compose up -d       # the first start also converts the demo films (about a minute)
scripts/fleet.sh           # 300 simulated displays (needs Rust)
```

Studio: http://localhost:8036 with `miura` (administrator), `okada` (editor) or `front` (read only). The password of all three is `IRODORI_DEMO_PASSWORD` in `.env`.

A display of your own, and the studio as a program (needs the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)):

```bash
(cd web && npm ci && npm run build)
cd desktop
cargo run -p irodori-studio
cargo run -p irodori-player -- --server http://127.0.0.1:8036 --window 960x540+100+80   # without --window: full screen
```

`docker compose down` stops everything, `docker compose down -v` also deletes the data.

## Tests

```bash
scripts/check.sh           # everything; `rust` or `web` for one part
```

| | |
|---|---|
| 13 | core: schedule across midnight and weeks, playlist position, clock, delays |
| 4 | cache of a display: power failure at every step, damaged files |
| 5 | server: storage clean-up, roles, versions, conversion, registration |
| 5 | outages with real connections: 300 displays, pulled cable during a download, crashes, announcements |
| 12 | studio logic: snapping, calendar, timeline |
| 8 | browser: from an empty server to a picture on a display, through an outage, and no dark frame when the layout changes |

## Good to know

- The company, its people and all pictures and films are **invented** and were made for this project.
- The 300 displays are simulated: the real display program, without a window, all on one computer. It has not been used with hundreds of real screens.
- The desktop programs were built and tried on Linux only.
- The server speaks HTTP and is reachable from its own computer only. Real displays need HTTPS in front of it (a reverse proxy) and another `ports` line in `compose.yaml`.
- **MinIO** is no longer maintained as open source. This project builds its last release, keeps it inside the container network without a port, and uses only plain S3 requests, so another S3 storage can take its place.
