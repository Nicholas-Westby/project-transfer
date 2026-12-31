//! The way from one core to another, which a test can close or make slow.

use project_transfer::core::AppCore;
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// B as A reaches it, until it is closed.
pub struct Door {
    pub at: SocketAddr,
    open: Arc<Mutex<Option<Vec<TcpStream>>>>,
    /// How long each 64 KiB take to B, in milliseconds.
    slow: Arc<AtomicU64>,
    /// The same for what B answers.
    late: Arc<AtomicU64>,
    /// How many bytes of B's answers came through.
    answered: Arc<AtomicU64>,
}

/// One direction of a connection.
struct Way {
    slow: Arc<AtomicU64>,
    through: Arc<AtomicU64>,
}

fn pump(mut from: TcpStream, mut to: TcpStream, way: Way) {
    let mut buf = vec![0; 64 * 1024];
    while let Ok(n) = from.read(&mut buf) {
        let slow = way.slow.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(slow));
        if n == 0 || to.write_all(&buf[..n]).is_err() {
            break;
        }
        way.through.fetch_add(n as u64, Ordering::Relaxed);
    }
    let _ = to.shutdown(Shutdown::Write);
}

impl Door {
    pub fn to(core: &AppCore) -> Door {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        let open = Arc::new(Mutex::new(Some(Vec::new())));
        let [slow, late, asked, answered]: [Arc<AtomicU64>; 4] = Default::default();
        let (lets, port) = (open.clone(), core.port());
        let (to_b, to_a) = (slow.clone(), late.clone());
        let back = answered.clone();
        std::thread::spawn(move || {
            for a in listener.incoming() {
                let (Ok(a), Some(all)) = (a, &mut *lets.lock().unwrap()) else {
                    continue;
                };
                let Ok(b) = TcpStream::connect(("127.0.0.1", port)) else {
                    continue;
                };
                for (from, to, slow, through) in [(&a, &b, &to_b, &asked), (&b, &a, &to_a, &back)] {
                    let _ = from.set_nodelay(true);
                    let (from, to) = (from.try_clone().unwrap(), to.try_clone().unwrap());
                    let way = Way {
                        slow: slow.clone(),
                        through: through.clone(),
                    };
                    std::thread::spawn(move || pump(from, to, way));
                }
                all.extend([a, b]);
            }
        });
        Door {
            at,
            open,
            slow,
            late,
            answered,
        }
    }

    /// How many bytes B answered so far, as far as they came through.
    pub fn answered(&self) -> u64 {
        self.answered.load(Ordering::Relaxed)
    }

    /// Each 64 KiB to B take this long from now on.
    pub fn slow(&self, ms: u64) {
        self.slow.store(ms, Ordering::Relaxed);
    }

    /// What B answers takes this long to come through from now on.
    pub fn answers_late(&self, ms: u64) {
        self.late.store(ms, Ordering::Relaxed);
    }

    /// Cuts what goes through and lets nothing in.
    pub fn close(&self) {
        for s in self.open.lock().unwrap().take().unwrap_or_default() {
            let _ = s.shutdown(Shutdown::Both);
        }
    }

    pub fn open(&self) {
        *self.open.lock().unwrap() = Some(Vec::new());
    }
}
