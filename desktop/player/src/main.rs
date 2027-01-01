//! The program on every display: the agent, and a window without borders that shows the agent's page.
//! `irodori-player --server http://signage.example:8036`
//! For trying it out: `--window 960x540+100+80 --dir ./display`
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use irodori_agent::{Agent, Config, Timing, screen};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

fn main() {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())).init();
    let args: Vec<String> = std::env::args().collect();
    let value = move |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let app = tauri::Builder::default().setup(move |app| {
        let window = value("--window").and_then(|v| geometry(&v));
        let size = app.primary_monitor()?.map_or((1920, 1080), |m| (m.size().width, m.size().height));
        let (width, height) = window.map_or(size, |w| (w[0] as u32, w[1] as u32));
        let agent = Agent::new(Config {
            server: value("--server").unwrap_or_else(|| "http://127.0.0.1:8036".into()).trim_end_matches('/').into(),
            dir: value("--dir").map_or(app.path().app_data_dir()?, Into::into),
            key: value("--key"),
            name: value("--name"),
            width,
            height,
            timing: Timing::default(),
        })?;
        let address = tauri::async_runtime::block_on(screen::serve(agent.clone(), 0))?;
        tauri::async_runtime::spawn(agent.run());

        // this window can only ever show the page of its own agent
        let page: tauri::Url = format!("http://{address}/").parse()?;
        let origin = page.origin();
        let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(page)).title("Irodori Player").on_navigation(move |to| to.origin() == origin);
        match window {
            Some([w, h, x, y]) => builder.inner_size(w.into(), h.into()).position(x.into(), y.into()),
            None => builder.fullscreen(true).decorations(false).always_on_top(true),
        }
        .build()?;
        Ok(())
    });
    app.run(tauri::generate_context!()).expect("the window could not be opened");
}

/// `960x540+100+80`
fn geometry(text: &str) -> Option<[i32; 4]> {
    let numbers: Vec<i32> = text.split(['x', '+']).map(|n| n.parse().ok()).collect::<Option<_>>()?;
    numbers.try_into().ok()
}
