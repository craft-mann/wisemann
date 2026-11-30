//! Folder watching (FR-COL-04): FSEvents through `notify`, debounced, so saving a file ten times in a
//! second re-reads it once. Events only say "something under this source changed"; the indexer's own
//! size/mtime/hash comparison decides what actually needs reading.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::mpsc;
use tokio::time::Instant;

pub struct Watches {
    tx: mpsc::UnboundedSender<String>,
    active: Mutex<HashMap<String, RecommendedWatcher>>,
}

impl Watches {
    /// `on_quiet` is called with a source id once no event for it has arrived for `debounce`.
    pub fn start(debounce: Duration, on_quiet: impl Fn(String) + Send + 'static) -> Watches {
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        tokio::spawn(async move {
            let mut due: HashMap<String, Instant> = HashMap::new();
            loop {
                let next = due.values().min().copied();
                let event = match next {
                    Some(t) => tokio::time::timeout_at(t, rx.recv()).await.ok(),
                    None => Some(rx.recv().await),
                };
                match event {
                    Some(Some(id)) => {
                        due.insert(id, Instant::now() + debounce);
                    }
                    Some(None) => return, // all senders gone
                    None => {
                        let now = Instant::now();
                        let ready: Vec<_> = due
                            .iter()
                            .filter(|(_, t)| **t <= now)
                            .map(|(id, _)| id.clone())
                            .collect();
                        for id in ready {
                            due.remove(&id);
                            on_quiet(id);
                        }
                    }
                }
            }
        });
        Watches {
            tx,
            active: Mutex::new(HashMap::new()),
        }
    }

    pub fn watch(&self, source_id: &str, path: &Path, recursive: bool) {
        let tx = self.tx.clone();
        let id = source_id.to_owned();
        let w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if res.is_ok() {
                let _ = tx.send(id.clone());
            }
        });
        let Ok(mut w) = w else { return };
        let mode = if recursive {
            RecursiveMode::Recursive
        } else {
            RecursiveMode::NonRecursive
        };
        if w.watch(path, mode).is_ok() {
            self.active
                .lock()
                .expect("watch registry")
                .insert(source_id.to_owned(), w);
        }
    }

    pub fn unwatch(&self, source_id: &str) {
        self.active
            .lock()
            .expect("watch registry")
            .remove(source_id);
    }
}
