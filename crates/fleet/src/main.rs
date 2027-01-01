//! `irodori-fleet displays --server URL --dir DIR [--batch KEY NAME COUNT WIDTH HEIGHT]…`
//! `irodori-fleet cable --listen ADDRESS --to ADDRESS`   Enter pulls the plug, Enter puts it back.
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use irodori_agent::Timing;
use irodori_fleet::{Batch, Fleet, cable::Cable};
use tokio::io::{AsyncBufReadExt, BufReader};

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into())).init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).with_context(|| format!("{name} is missing"));
    match args.first().map(String::as_str) {
        Some("displays") => displays(value("--server")?, value("--dir")?, &args).await,
        Some("cable") => cable(value("--listen")?, value("--to")?).await,
        _ => bail!("use: irodori-fleet displays … | irodori-fleet cable …"),
    }
}

async fn displays(server: &str, dir: &str, args: &[String]) -> Result<()> {
    let batches = args.iter().enumerate().filter(|(_, a)| *a == "--batch").map(|(i, _)| {
        let [key, name, count, width, height] = args.get(i + 1..i + 6).context("--batch needs five values")? else { bail!("--batch needs five values") };
        Ok(Batch { key: key.clone(), name: name.clone(), count: count.parse()?, width: width.parse()?, height: height.parse()? })
    });
    let fleet = Fleet::start(server.trim_end_matches('/'), dir.as_ref(), &batches.collect::<Result<Vec<_>>>()?, &Timing::default())?;
    println!("画面 {} 台を動かしています（Ctrl+C で終了）", fleet.agents.len());
    let (mut last, mut since) = (String::new(), None);
    loop {
        let views: Vec<_> = fleet.agents.iter().map(|a| a.view().borrow().clone()).collect();
        let (online, fetching) = (views.iter().filter(|v| v.online).count(), views.iter().filter(|v| v.next.is_some()).count());
        let line = format!("接続中 {online:>4} 台   取得中 {fetching:>4} 台");
        if fetching > 0 && since.is_none() {
            since = Some(Instant::now());
        }
        if line != last {
            println!("{line}");
            last = line;
        }
        if fetching == 0 && let Some(s) = since.take() {
            println!("全台の切り替えが終わりました（{:.1} 秒）", s.elapsed().as_secs_f64());
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

async fn cable(listen: &str, to: &str) -> Result<()> {
    let cable = Cable::lay(listen, to.parse()?).await?;
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    println!("LAN ケーブル: {} → {to}\nEnter キーで抜く・挿す", cable.address);
    for pulled in [true, false].into_iter().cycle() {
        if lines.next_line().await?.is_none() {
            break;
        }
        if pulled { cable.pull() } else { cable.plug() }
        println!("{}", if pulled { "✕ ケーブルを抜きました" } else { "● ケーブルを挿しました" });
    }
    Ok(())
}
