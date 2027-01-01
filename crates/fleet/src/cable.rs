//! A cable between displays and the server. Pulled out, it behaves like a real one: nobody is told,
//! the data just stops coming.
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

pub struct Cable {
    pub address: SocketAddr,
    plugged: watch::Sender<bool>,
    /// Bytes from the server to the displays.
    pub carried: Arc<AtomicU64>,
    /// Bytes per second for each connection; 0 is as fast as it goes.
    pub speed: Arc<AtomicU64>,
}

impl Cable {
    pub async fn lay(listen: &str, server: SocketAddr) -> std::io::Result<Self> {
        let listener = TcpListener::bind(listen).await?;
        let cable = Self { address: listener.local_addr()?, plugged: watch::Sender::new(true), carried: Arc::default(), speed: Arc::default() };
        let (plugged, carried, speed) = (cable.plugged.clone(), cable.carried.clone(), cable.speed.clone());
        tokio::spawn(async move {
            while let Ok((display, _)) = listener.accept().await {
                let (plugged, carried, speed) = (plugged.subscribe(), carried.clone(), speed.clone());
                tokio::spawn(async move {
                    let mut wait = plugged.clone();
                    let _ = wait.wait_for(|p| *p).await;
                    let Ok(server) = TcpStream::connect(server).await else { return };
                    let ((from_display, to_display), (from_server, to_server)) = (display.into_split(), server.into_split());
                    tokio::select! {
                        () = carry(from_display, to_server, plugged.clone(), None) => {}
                        () = carry(from_server, to_display, plugged, Some((carried, speed))) => {}
                    }
                });
            }
        });
        Ok(cable)
    }
    pub fn pull(&self) {
        self.plugged.send_replace(false);
    }
    pub fn plug(&self) {
        self.plugged.send_replace(true);
    }
}

async fn carry(mut from: OwnedReadHalf, mut to: OwnedWriteHalf, mut plugged: watch::Receiver<bool>, meter: Option<(Arc<AtomicU64>, Arc<AtomicU64>)>) {
    let mut buffer = vec![0; 16 * 1024];
    loop {
        let n = tokio::select! {
            r = from.read(&mut buffer) => match r { Ok(n) if n > 0 => n, _ => return },
            _ = plugged.wait_for(|p| !*p) => 0,
        };
        if n == 0 || !*plugged.borrow() {
            // what was on its way is lost, so this connection can never be used again
            let _ = plugged.wait_for(|p| *p).await;
            return;
        }
        if let Some((carried, speed)) = &meter {
            carried.fetch_add(n as u64, Relaxed);
            match speed.load(Relaxed) {
                0 => {}
                s => tokio::time::sleep(Duration::from_secs_f64(n as f64 / s as f64)).await,
            }
        }
        if to.write_all(&buffer[..n]).await.is_err() {
            return;
        }
    }
}
