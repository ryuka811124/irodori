//! The files of a display on its own disk.
//!
//! ```text
//! files/<sha256>   complete and checked files
//! partial/<sha256> downloads that were interrupted; they are continued, not repeated
//! active.json      the programme on the screen
//! next.json        the programme that is being fetched
//! ```
//! One rule holds at every moment, also when the power fails between two lines of this file:
//! everything that `active.json` needs is in `files/`.
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};

use irodori_core::sync::garbage;
use irodori_core::{Programme, hex};
use serde::{Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};

pub struct Cache {
    dir: PathBuf,
    disk: Disk,
    files: BTreeSet<String>,
    active: Option<Programme>,
    next: Option<Programme>,
}

impl Cache {
    pub fn open(dir: impl Into<PathBuf>) -> io::Result<Self> {
        Self::with_disk(dir.into(), Disk::default())
    }

    fn with_disk(dir: PathBuf, disk: Disk) -> io::Result<Self> {
        for d in ["files", "partial"] {
            fs::create_dir_all(dir.join(d))?;
        }
        let files = fs::read_dir(dir.join("files"))?.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| is_sha(n)).collect();
        let mut cache = Self { active: read(&dir.join("active.json")), next: read(&dir.join("next.json")), dir, disk, files };
        cache.drop_wrong_sizes();
        Ok(cache)
    }

    pub fn active(&self) -> Option<&Programme> {
        self.active.as_ref()
    }
    pub fn next(&self) -> Option<&Programme> {
        self.next.as_ref()
    }
    pub fn files(&self) -> &BTreeSet<String> {
        &self.files
    }
    pub fn path(&self, sha: &str) -> Option<PathBuf> {
        self.files.contains(sha).then(|| self.dir.join("files").join(sha))
    }
    pub fn partial(&self, sha: &str) -> PathBuf {
        assert!(is_sha(sha), "file names come from the server and are checked before");
        self.dir.join("partial").join(sha)
    }
    pub fn bytes(&self) -> u64 {
        self.files.iter().filter_map(|f| fs::metadata(self.dir.join("files").join(f)).ok()).map(|m| m.len()).sum()
    }

    /// Remembers what is being fetched, so that a restart goes on with it.
    pub fn stage(&mut self, next: Programme) -> io::Result<()> {
        if let Some(bad) = next.files.keys().find(|f| !is_sha(f)) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, format!("not a file name: {bad}")));
        }
        self.write_json("next.json", &next)?;
        self.next = Some(next);
        Ok(())
    }

    /// Moves a finished download into the cache if its content is what the name promises.
    pub fn accept(&mut self, sha: &str) -> io::Result<bool> {
        let partial = self.partial(sha);
        if digest(&partial)? != sha {
            self.disk.remove(&partial)?;
            return Ok(false);
        }
        self.disk.sync(&partial)?;
        self.disk.rename(&partial, &self.dir.join("files").join(sha))?;
        self.files.insert(sha.into());
        Ok(true)
    }

    /// Puts the fetched programme on the screen. The change is one rename: before it the old programme
    /// is complete, after it the new one.
    pub fn activate(&mut self) -> io::Result<()> {
        let next = self.next.as_ref().ok_or_else(|| io::Error::other("nothing has been fetched"))?;
        if let Some(missing) = next.files.keys().find(|f| !self.files.contains(*f)) {
            return Err(io::Error::other(format!("{missing} is missing")));
        }
        self.write_json("active.json", next)?;
        self.active = self.next.take();
        self.disk.remove(&self.dir.join("next.json"))?;
        self.clean()
    }

    /// Deletes what neither the running nor the next programme needs.
    pub fn clean(&mut self) -> io::Result<()> {
        let in_use: Vec<&Programme> = self.active.iter().chain(&self.next).collect();
        for sha in garbage(&self.files, &in_use) {
            self.disk.remove(&self.dir.join("files").join(&sha))?;
            self.files.remove(&sha);
        }
        for e in fs::read_dir(self.dir.join("partial"))?.flatten() {
            if !e.file_name().to_str().is_some_and(|n| self.next.as_ref().is_some_and(|p| p.files.contains_key(n))) {
                self.disk.remove(&e.path())?;
            }
        }
        Ok(())
    }

    /// Reads every file again and drops the damaged ones. Returns their names.
    pub fn check(&mut self) -> io::Result<Vec<String>> {
        let bad: Vec<String> = self.files.iter().filter(|f| digest(&self.dir.join("files").join(f)).ok().as_ref() != Some(f)).cloned().collect();
        for sha in &bad {
            self.disk.remove(&self.dir.join("files").join(sha))?;
            self.files.remove(sha);
        }
        Ok(bad)
    }

    /// Files of the running programme that got lost or damaged.
    pub fn holes(&self) -> bool {
        self.active.as_ref().is_some_and(|p| p.files.keys().any(|f| !self.files.contains(f)))
    }

    fn drop_wrong_sizes(&mut self) {
        let wanted: Vec<(String, u64)> = self.active.iter().chain(&self.next).flat_map(|p| p.files.iter().map(|(s, f)| (s.clone(), f.size))).collect();
        for (sha, size) in wanted {
            let path = self.dir.join("files").join(&sha);
            if self.files.contains(&sha) && fs::metadata(&path).map(|m| m.len()).ok() != Some(size) {
                let _ = fs::remove_file(path);
                self.files.remove(&sha);
            }
        }
    }

    pub fn write_json<T: Serialize>(&self, name: &str, value: &T) -> io::Result<()> {
        let (path, new) = (self.dir.join(name), self.dir.join(format!("{name}.new")));
        self.disk.write(&new, &serde_json::to_vec(value)?)?;
        self.disk.sync(&new)?;
        self.disk.rename(&new, &path)
    }
    pub fn read_json<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        read(&self.dir.join(name))
    }
    pub fn remove(&self, name: &str) -> io::Result<()> {
        self.disk.remove(&self.dir.join(name))
    }
    /// The display was removed on the server: start again like a new one.
    pub fn forget(&mut self) -> io::Result<()> {
        (self.active, self.next) = (None, None);
        for name in ["display.json", "waiting.json", "active.json", "next.json", "emergencies.json"] {
            self.remove(name)?;
        }
        self.clean()
    }
}

pub fn is_sha(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

pub fn digest(path: &Path) -> io::Result<String> {
    let (mut file, mut hash, mut buffer) = (File::open(path)?, Sha256::new(), vec![0; 128 * 1024]);
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(hex(&hash.finalize())),
            n => hash.update(&buffer[..n]),
        }
    }
}

/// Every change of the disk goes through here. Tests let the power fail at any of these steps.
struct Disk {
    steps_left: AtomicI64,
}

impl Default for Disk {
    fn default() -> Self {
        Self { steps_left: AtomicI64::new(i64::MAX) }
    }
}

impl Disk {
    fn step(&self) -> io::Result<()> {
        if self.steps_left.fetch_sub(1, Ordering::Relaxed) > 0 { Ok(()) } else { Err(io::Error::other("power failure")) }
    }
    fn write(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        let ok = self.step();
        let mut f = OpenOptions::new().create(true).write(true).truncate(true).open(path)?;
        f.write_all(if ok.is_ok() { data } else { &data[..data.len() / 2] })?;
        ok
    }
    fn sync(&self, path: &Path) -> io::Result<()> {
        self.step()?;
        File::open(path)?.sync_all()
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.step()?;
        fs::rename(from, to)?;
        if let Some(folder) = to.parent() {
            File::open(folder)?.sync_all()?; // without this the new name itself can get lost
        }
        Ok(())
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        self.step()?;
        match fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use irodori_core::File as Entry;

    use super::*;

    fn sha(data: &[u8]) -> String {
        hex(&Sha256::digest(data))
    }
    fn programme(name: &str, files: &[&[u8]]) -> Programme {
        Programme { group: name.into(), files: files.iter().map(|d| (sha(d), Entry { size: d.len() as u64, mime: "image/webp".into() })).collect(), ..Default::default() }
    }
    /// Fetches like the real thing, from a server that is always there.
    fn update(cache: &mut Cache, next: &Programme, data: &[&[u8]]) -> io::Result<()> {
        if cache.next() != Some(next) {
            cache.stage(next.clone())?;
        }
        for d in data.iter().filter(|d| next.files.contains_key(&sha(d))) {
            if !cache.files().contains(&sha(d)) {
                cache.disk.write(&cache.partial(&sha(d)), d)?;
                cache.accept(&sha(d))?;
            }
        }
        cache.activate()
    }
    fn complete(cache: &Cache) {
        for f in cache.active().unwrap().files.keys() {
            assert_eq!(&digest(&cache.path(f).expect("the running programme is complete")).unwrap(), f);
        }
    }

    #[test]
    fn a_power_failure_at_any_step_leaves_a_complete_programme() {
        let data: [&[u8]; 4] = [b"first picture", b"shared picture", b"new picture", b"a longer new film"];
        let (old, new) = (programme("old", &data[..2]), programme("new", &data[1..]));
        let mut failures = 0;
        for steps in 0.. {
            let dir = tempfile::tempdir().unwrap();
            update(&mut Cache::open(dir.path()).unwrap(), &old, &data).unwrap();
            let mut cache = Cache::with_disk(dir.path().into(), Disk { steps_left: AtomicI64::new(steps) }).unwrap();
            let done = update(&mut cache, &new, &data).is_ok();
            drop(cache);

            let mut cache = Cache::open(dir.path()).unwrap(); // the display starts again
            complete(&cache);
            assert!([&old, &new].contains(&cache.active().unwrap()));
            if cache.active() != Some(&new) {
                update(&mut cache, &new, &data).unwrap();
            }
            cache.clean().unwrap();
            complete(&cache);
            assert_eq!(cache.active(), Some(&new));
            assert_eq!(cache.files().len(), 3, "nothing old stays behind");
            if done {
                break;
            }
            failures += 1;
        }
        // plan 3, two files 3 each, activation 3, two deletions
        assert_eq!(failures, 14, "every write, sync, rename and deletion has failed once");
    }

    #[test]
    fn a_damaged_download_is_not_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let mut cache = Cache::open(dir.path()).unwrap();
        let name = sha(b"good");
        fs::write(cache.partial(&name), b"goof").unwrap();
        assert!(!cache.accept(&name).unwrap());
        assert!(cache.path(&name).is_none() && !cache.partial(&name).exists());
    }

    #[test]
    fn finds_files_that_changed_on_the_disk() {
        let dir = tempfile::tempdir().unwrap();
        let mut cache = Cache::open(dir.path()).unwrap();
        update(&mut cache, &programme("p", &[b"one", b"two"]), &[b"one", b"two"]).unwrap();
        assert!(cache.check().unwrap().is_empty() && !cache.holes());
        fs::write(dir.path().join("files").join(sha(b"two")), b"twa").unwrap();
        assert_eq!(cache.check().unwrap(), vec![sha(b"two")]);
        assert!(cache.holes());
        fs::write(dir.path().join("files").join(sha(b"one")), b"short!").unwrap();
        assert!(Cache::open(dir.path()).unwrap().files().is_empty());
    }

    #[test]
    fn names_that_are_not_hashes_never_reach_the_disk() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = programme("p", &[]);
        p.files.insert("../../etc/passwd".into(), Entry { size: 1, mime: String::new() });
        assert!(Cache::open(dir.path()).unwrap().stage(p).is_err());
    }
}
