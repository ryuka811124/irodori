//! Many displays in one process, and a network cable that can be pulled.
pub mod cable;

use std::path::Path;
use std::sync::Arc;

use irodori_agent::{Agent, Config, Timing};
use tokio::task::JoinSet;

pub struct Fleet {
    pub agents: Vec<Arc<Agent>>,
    _running: JoinSet<()>,
}

/// Displays that are set up together: one registration key, one size.
pub struct Batch {
    pub key: String,
    pub name: String,
    pub count: usize,
    pub width: u32,
    pub height: u32,
}

impl Fleet {
    /// Every display has its own folder, identity, connection and clock. Nothing is shared between them.
    pub fn start(server: &str, dir: &Path, batches: &[Batch], timing: &Timing) -> anyhow::Result<Self> {
        let (mut agents, mut running) = (vec![], JoinSet::new());
        for b in batches {
            for n in 1..=b.count {
                let name = format!("{} {n:03}", b.name);
                let agent = Agent::new(Config { server: server.into(), dir: dir.join(&name), key: Some(b.key.clone()), name: Some(name), width: b.width, height: b.height, timing: timing.clone() })?;
                running.spawn(agent.clone().run());
                agents.push(agent);
            }
        }
        Ok(Self { agents, _running: running })
    }

    /// How many displays are connected, and how many show this programme.
    pub fn count(&self, hash: &str) -> (usize, usize) {
        let views = self.agents.iter().map(|a| a.view().borrow().clone());
        views.fold((0, 0), |(online, showing), v| (online + usize::from(v.online), showing + usize::from(v.hash.as_deref() == Some(hash))))
    }
}
