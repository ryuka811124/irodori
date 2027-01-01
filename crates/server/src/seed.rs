//! The demo company "汐浜グループ": five groups of displays with playlists, layouts and a schedule.
//! Runs once, on an empty database. Company, shops and people are invented.
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::{Value, json};

use crate::app::App;
use crate::{add_user, docs, media, publish};

const WHO: &str = "三浦 遥";

pub async fn fill(app: &App, folder: &Path, password: &str) -> Result<()> {
    if app.db().prepare("SELECT 1 FROM users")?.exists([])? {
        return Ok(());
    }
    for (login, name, role) in [("miura", WHO, "admin"), ("okada", "岡田 蓮", "editor"), ("front", "受付", "viewer")] {
        add_user(&app.db(), login, name, role, password)?;
    }
    let mut ids = HashMap::new();
    for name in ["海とモール.mp4", "館内案内.jpg", "パン工房こむぎ.jpg", "冬の大セール（動画）.mp4", "冬の大セール.jpg", "冬の大セール（縦）.jpg", "ゆずティー（縦・動画）.mp4", "ようこそ.jpg", "社員食堂の献立.jpg", "機械の安全.mp4", "指差し呼称.jpg", "無災害記録.jpg", "火の用心.jpg", "イルミネーション（動画）.mp4", "イルミネーション.jpg"] {
        let copy = tempfile::NamedTempFile::new()?.into_temp_path();
        tokio::fs::copy(folder.join(name), &copy).await.with_context(|| format!("{name} is missing"))?;
        let id = media::add(app, name, WHO, copy).map_err(|p| anyhow::anyhow!(p.1))?;
        ids.insert(name.rsplit_once('.').expect("all have an extension").0.to_owned(), id);
    }
    while app.db().query_row("SELECT count(*) FROM media WHERE state IN ('waiting', 'working')", [], |r| r.get::<_, i64>(0))? > 0 {
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    let write = |kind: &str, id: &str, body: Value| docs::write(&app.db(), kind, id, 0, body).map_err(|p| anyhow::anyhow!("{kind} {id}: {}", p.1));

    let list = |items: &[(&str, u64)]| -> Value { items.iter().map(|(name, s)| json!({ "media": ids[*name], "ms": s * 1000, "fit": "cover" })).collect() };
    for (id, name, items) in [
        ("mall", "館内のご案内", &[("海とモール", 8), ("館内案内", 8), ("パン工房こむぎ", 8)][..]),
        ("sale", "冬のセール", &[("冬の大セール（動画）", 8), ("冬の大セール", 6)]),
        ("tall", "入口の縦型ポスター", &[("冬の大セール（縦）", 8), ("ゆずティー（縦・動画）", 8)]),
        ("lobby", "本社ロビー", &[("ようこそ", 10), ("海とモール", 8)]),
        ("canteen", "社員食堂", &[("社員食堂の献立", 12)]),
        ("safety", "安全活動", &[("機械の安全", 8), ("指差し呼称", 8), ("無災害記録", 6), ("火の用心", 6)]),
        ("light", "イルミネーション", &[("イルミネーション（動画）", 8), ("イルミネーション", 8)]),
    ] {
        write("playlist", id, json!({ "name": name, "items": list(items) }))?;
    }

    let frame = |id: &str, x: i32, y: i32, w: i32, h: i32, list: &str| json!({ "id": id, "x": x, "y": y, "w": w, "h": h, "kind": "playlist", "playlist": list });
    let ticker = |y: i32, h: i32, fill: &str, text: &str| json!({ "id": "ticker", "x": 0, "y": y, "w": 1920, "h": h, "kind": "ticker", "text": text, "size": h * 45 / 100, "color": "#ffffff", "fill": fill, "speed": 170 });
    let clock = |x: i32, y: i32, w: i32, h: i32, color: &str, fill: &str| json!({ "id": "clock", "x": x, "y": y, "w": w, "h": h, "kind": "clock", "size": h * 46 / 100, "color": color, "fill": fill, "date": true });
    let text = |x: i32, y: i32, w: i32, h: i32, size: i32, color: &str, fill: &str, text: &str| json!({ "id": "text", "x": x, "y": y, "w": w, "h": h, "kind": "text", "text": text, "size": size, "color": color, "fill": fill, "align": "left" });
    for (id, name, width, height, zones) in [
        ("mall", "館内 標準", 1920, 1080, json!([frame("main", 0, 0, 1440, 810, "mall"), frame("side", 1440, 0, 480, 810, "tall"), clock(0, 810, 480, 150, "#0f766e", "#f0fdfa"), text(480, 810, 1440, 150, 46, "#134e4a", "#ccfbf1", "営業時間 10:00〜21:00　総合案内は 1 階 中央口です"), ticker(960, 120, "#0f766e", "1 階「パン工房こむぎ」がオープンしました　　駐車場は 3,000 円以上のお買い上げで 3 時間無料です　　歩きスマホは危険です。立ち止まってご利用ください")])),
        ("sale", "セール 全面", 1920, 1080, json!([frame("main", 0, 0, 1920, 960, "sale"), ticker(960, 120, "#10302d", "冬の大セールは 1 月 11 日（月）まで　　レシート 5,000 円分で抽選会に参加できます（1 階 中央広場）")])),
        ("gate", "入口 縦型", 1080, 1920, json!([frame("main", 0, 0, 1080, 1700, "tall"), clock(0, 1700, 1080, 220, "#ffffff", "#0f766e")])),
        ("lobby", "本社ロビー", 1920, 1080, json!([frame("main", 0, 0, 1920, 900, "lobby"), text(0, 900, 1380, 180, 60, "#ffffff", "#0c4a6e", "本日もお越しいただき、ありがとうございます"), clock(1380, 900, 540, 180, "#0c4a6e", "#e0f2fe")])),
        ("night", "夜間（時計だけ）", 1920, 1080, json!([clock(360, 240, 1200, 600, "#5eead4", "#0b1615")])),
        ("factory", "工場 標準", 1920, 1080, json!([frame("main", 0, 0, 1440, 810, "safety"), clock(1440, 0, 480, 220, "#111827", "#facc15"), text(1440, 220, 480, 590, 38, "#f8fafc", "#1e293b", "今日の確認\n\n・保護めがね\n・足元の油\n・非常停止の位置\n・通路に物を置かない"), ticker(810, 270, "#14532d", "ご安全に　　本日の避難訓練は 15:00 からです　　ヘルメットのあごひもを確かめましょう")])),
        ("canteen", "食堂の昼", 1920, 1080, json!([frame("main", 0, 0, 1920, 1080, "canteen")])),
        ("square", "大型ビジョン", 1920, 1080, json!([frame("main", 0, 0, 1920, 1080, "mall")])),
        ("light", "夜のイルミネーション", 1920, 1080, json!([frame("main", 0, 0, 1920, 1080, "light")])),
    ] {
        write("layout", id, json!({ "name": name, "width": width, "height": height, "background": "#0b1615", "zones": zones }))?;
    }

    for (id, name, site, portrait, fallback) in [("mall", "館内モニター", "汐浜モール", false, "mall"), ("gate", "入口の柱", "汐浜モール", true, "gate"), ("lobby", "本社ロビー", "本社", false, "lobby"), ("factory", "工場の食堂と通路", "汐浜工場", false, "factory"), ("square", "駅前大型ビジョン", "駅前広場", false, "square")] {
        write("group", id, json!({ "name": name, "site": site, "portrait": portrait, "fallback": fallback }))?;
    }
    for (id, name, group, layout, from, until, days, start, end, priority, color) in [
        ("sale", "冬の大セール", "mall", "sale", "2027-01-02", Some("2027-01-11"), 127, 10, 21, 3, "#f43f5e"),
        ("canteen", "昼の献立", "factory", "canteen", "2027-01-01", None, 31, 11, 13, 2, "#f59e0b"),
        ("light", "イルミネーション", "square", "light", "2026-12-01", Some("2027-02-14"), 127, 17, 22, 2, "#8b5cf6"),
        ("night", "夜間", "lobby", "night", "2026-12-01", None, 127, 20, 7, 2, "#0ea5e9"),
    ] {
        write("entry", id, json!({ "name": name, "groups": [group], "layout": layout, "from": from, "until": until, "days": days, "start": start * 60, "end": end * 60, "priority": priority, "color": color }))?;
    }
    let groups = ["mall", "gate", "lobby", "factory", "square"].map(String::from);
    publish::publish_groups(app, &groups, WHO).map_err(|p| anyhow::anyhow!(p.1))?;
    tracing::info!("the demo company is ready");
    Ok(())
}
