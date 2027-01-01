//! A display without a window: shows its page in any browser on the same computer.
//! `irodori-agent --server http://localhost:8036 --dir ./display --port 8050`
use irodori_agent::{Agent, Config, Timing, screen};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())).init();
    let args: Vec<String> = std::env::args().collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let number = |name: &str, default: u32| value(name).and_then(|v| v.parse().ok()).unwrap_or(default);
    let agent = Agent::new(Config {
        server: value("--server").unwrap_or_else(|| "http://localhost:8036".into()).trim_end_matches('/').into(),
        dir: value("--dir").unwrap_or_else(|| "display".into()).into(),
        key: value("--key"),
        name: value("--name"),
        width: number("--width", 1920),
        height: number("--height", 1080),
        timing: Timing::default(),
    })?;
    let address = screen::serve(agent.clone(), number("--port", 8050) as u16).await?;
    tracing::info!("the screen is at http://{address}");
    agent.run().await;
    Ok(())
}
