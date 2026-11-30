//! Remote image cache: downloads icons/covers to disk with a small worker pool.
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub enum ImgState {
    Loading,
    Ready(PathBuf),
    Failed,
}

pub struct Images {
    dir: PathBuf,
    map: HashMap<String, ImgState>,
    jobs: Sender<(String, PathBuf)>,
    done: Receiver<(String, bool)>,
}

fn key_path(dir: &std::path::Path, url: &str) -> PathBuf {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    let ext = url.rsplit('.').next().filter(|e| e.len() <= 4 && !e.contains('/')).unwrap_or("png");
    dir.join(format!("{:016x}.{ext}", h.finish()))
}

impl Images {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        let (jtx, jrx) = channel::<(String, PathBuf)>();
        let (dtx, drx) = channel::<(String, bool)>();
        let jrx = Arc::new(Mutex::new(jrx));
        for _ in 0..6 {
            let jrx = jrx.clone();
            let dtx = dtx.clone();
            std::thread::spawn(move || loop {
                let job = { jrx.lock().unwrap().recv() };
                let Ok((url, dest)) = job else { break };
                let ok = fetch(&url, &dest);
                let _ = dtx.send((url, ok));
            });
        }
        Self { dir, map: HashMap::new(), jobs: jtx, done: drx }
    }

    /// Returns the local path if available, otherwise queues a download.
    pub fn get(&mut self, url: &str) -> Option<PathBuf> {
        if url.is_empty() {
            return None;
        }
        match self.map.get(url) {
            Some(ImgState::Ready(p)) => return Some(p.clone()),
            Some(ImgState::Loading) | Some(ImgState::Failed) => return None,
            None => {}
        }
        let dest = key_path(&self.dir, url);
        if dest.exists() {
            self.map.insert(url.to_string(), ImgState::Ready(dest.clone()));
            return Some(dest);
        }
        self.map.insert(url.to_string(), ImgState::Loading);
        let _ = self.jobs.send((url.to_string(), dest));
        None
    }

    /// True once a download of this address has been tried and came back with nothing.
    pub fn failed(&self, url: &str) -> bool {
        matches!(self.map.get(url), Some(ImgState::Failed))
    }

    /// Apply finished downloads; returns true if anything changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok((url, ok)) = self.done.try_recv() {
            let st = if ok { ImgState::Ready(key_path(&self.dir, &url)) } else { ImgState::Failed };
            self.map.insert(url, st);
            changed = true;
        }
        changed
    }
}

fn fetch(url: &str, dest: &std::path::Path) -> bool {
    let Ok(resp) = kastrel_core::thunderstore::agent().get(url).timeout(std::time::Duration::from_secs(15)).call() else {
        return false;
    };
    let mut buf = Vec::new();
    if std::io::Read::read_to_end(&mut resp.into_reader(), &mut buf).is_err() || buf.is_empty() {
        return false;
    }
    let tmp = dest.with_extension("part");
    std::fs::write(&tmp, &buf).is_ok() && std::fs::rename(&tmp, dest).is_ok()
}
