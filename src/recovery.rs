//! Copies of unsaved work that survive a crash.
//!
//! Every running window keeps one ordinary `.runes` file in the recovery
//! folder while its document has unsaved changes. Saving, closing and quitting
//! remove it, so a file that is left over belongs to a window that ended
//! unexpectedly.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::document::Document;
use crate::model::{DocumentFile, Font};

/// Work that may get lost between two copies.
const INTERVAL: Duration = Duration::from_secs(30);

pub struct Recovery {
    dir: PathBuf,
    /// Name shared by the files of this window.
    stem: String,
    last_font: Option<Font>,
    last_time: Option<Instant>,
    writer: Option<std::thread::JoinHandle<()>>,
    /// Keeps the marker open; other windows can tell from it that this one
    /// still runs.
    _marker: Option<std::fs::File>,
}

/// Work another window left behind.
#[derive(Clone, Debug, PartialEq)]
pub struct Abandoned {
    pub copy: PathBuf,
    /// File the document was opened from.
    pub origin: Option<PathBuf>,
    pub name: String,
    /// Seconds since the Unix epoch.
    pub time: u64,
}

impl Recovery {
    pub fn new(dir: PathBuf) -> Self {
        static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let number = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let stem = format!("{}-{number}", std::process::id());
        // A process number can come back; its old files are somebody else's.
        let stem = if dir.join(format!("{stem}.runes")).exists() {
            format!("{stem}-{}", crate::store::now_secs())
        } else {
            stem
        };
        let marker = std::fs::create_dir_all(&dir)
            .ok()
            .and_then(|()| open_marker(&dir.join(format!("{stem}.lock"))));
        Self {
            dir,
            stem,
            last_font: None,
            last_time: None,
            writer: None,
            _marker: marker,
        }
    }

    fn file(&self, extension: &str) -> PathBuf {
        self.dir.join(format!("{}.{extension}", self.stem))
    }

    /// Writes a copy when there is unsaved work that has none yet. Returns the
    /// time until the next copy is due.
    pub fn update(&mut self, doc: &Document) -> Option<Duration> {
        if !doc.dirty {
            self.clear();
            return None;
        }
        if self.last_font.as_ref() == Some(&doc.font) {
            return None;
        }
        // The first change starts the clock, so a short edit is not written.
        let last = *self.last_time.get_or_insert_with(Instant::now);
        let waited = last.elapsed();
        if waited < INTERVAL {
            return Some(INTERVAL - waited);
        }
        self.write(doc);
        Some(INTERVAL)
    }

    /// Writes a copy right away. Large fonts are stored in the background.
    pub fn write(&mut self, doc: &Document) {
        self.finish_writing();
        self.last_font = Some(doc.font.clone());
        self.last_time = Some(Instant::now());
        let (copy, origin) = (self.file("runes"), self.file("path"));
        let file = DocumentFile::wrap_document(doc.font.clone(), doc.active_master);
        let path = doc.path.clone();
        self.writer = Some(std::thread::spawn(move || {
            let Ok(json) = file.to_json() else { return };
            match path {
                Some(path) => {
                    let _ = std::fs::write(&origin, path.to_string_lossy().as_bytes());
                }
                None => {
                    let _ = std::fs::remove_file(&origin);
                }
            }
            let _ = crate::fileio::write_atomically(&copy, json.as_bytes());
        }));
    }

    fn finish_writing(&mut self) {
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }

    /// The document is saved or gone; nothing needs to be recovered.
    pub fn clear(&mut self) {
        if self.last_time.take().is_none() {
            return;
        }
        self.finish_writing();
        self.last_font = None;
        for extension in ["runes", "path"] {
            let _ = std::fs::remove_file(self.file(extension));
        }
    }

    /// Copies whose window no longer runs, the newest first.
    pub fn abandoned(&self) -> Vec<Abandoned> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut found: Vec<Abandoned> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "runes")
            })
            .filter(|path| {
                !path
                    .file_stem()
                    .is_some_and(|stem| stem == self.stem.as_str())
            })
            .filter(|path| !is_running(&path.with_extension("lock")))
            .filter_map(|copy| {
                let name = Document::open(&copy).ok()?.font.family_name.clone();
                let modified = std::fs::metadata(&copy)
                    .and_then(|data| data.modified())
                    .ok()?;
                let time = modified
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()?
                    .as_secs();
                let origin = std::fs::read_to_string(copy.with_extension("path")).ok();
                Some(Abandoned {
                    copy,
                    origin: origin.map(PathBuf::from),
                    name,
                    time,
                })
            })
            .collect();
        found.sort_by_key(|entry| std::cmp::Reverse(entry.time));
        found
    }
}

impl Drop for Recovery {
    fn drop(&mut self) {
        self.finish_writing();
        self._marker = None;
        let _ = std::fs::remove_file(self.file("lock"));
    }
}

impl Abandoned {
    /// Opens the copy under the name of the original. It counts as unsaved,
    /// because the original does not contain the changes.
    pub fn restore(&self) -> Result<Document, crate::document::FileError> {
        let mut doc = Document::open(&self.copy)?;
        doc.path = self.origin.clone();
        doc.mark_dirty();
        Ok(doc)
    }

    pub fn discard(&self) {
        for extension in ["runes", "path", "lock"] {
            let _ = std::fs::remove_file(self.copy.with_extension(extension));
        }
    }
}

/// The marker holds the process number. On Windows nobody else can open it
/// while this process runs.
fn open_marker(path: &Path) -> Option<std::fs::File> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    let mut file = options.open(path).ok()?;
    let _ = write!(file, "{}", std::process::id());
    Some(file)
}

#[cfg(windows)]
fn is_running(marker: &Path) -> bool {
    marker.exists()
        && std::fs::OpenOptions::new()
            .write(true)
            .open(marker)
            .is_err()
}

#[cfg(not(windows))]
fn is_running(marker: &Path) -> bool {
    let Ok(process) = std::fs::read_to_string(marker) else {
        return false;
    };
    process.trim().parse::<u32>().is_ok_and(|process| {
        std::process::Command::new("kill")
            .args(["-0", &process.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_font;

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("runes-recovery-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn edited(name: &str) -> Document {
        let mut doc = Document::new(build_demo_font());
        doc.font.family_name = name.to_string();
        // Files carry the sidebearings the outlines have.
        doc.font.sync_sidebearings();
        doc.refresh_dirty();
        doc
    }

    #[test]
    fn only_work_of_ended_windows_is_offered() {
        let dir = folder("offer");
        let mut crashed = Recovery::new(dir.clone());
        let mut doc = edited("Lost");
        doc.path = Some(PathBuf::from("C:/fonts/Lost.runes"));
        crashed.write(&doc);
        crashed.finish_writing();
        let next = Recovery::new(dir.clone());
        assert!(next.abandoned().is_empty(), "the other window still runs");
        drop(crashed);
        let found = next.abandoned();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Lost");
        let restored = found[0].restore().unwrap();
        assert_eq!(restored.font, doc.font);
        assert_eq!(restored.path, doc.path);
        assert!(restored.dirty);
        found[0].discard();
        assert!(next.abandoned().is_empty());
        drop(next);
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            0,
            "nothing stays behind"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_documents_need_no_copy() {
        let dir = folder("saved");
        let mut recovery = Recovery::new(dir.clone());
        let mut doc = edited("Work");
        assert!(
            recovery.update(&doc).is_some(),
            "the first copy waits a moment"
        );
        recovery.write(&doc);
        assert_eq!(recovery.update(&doc), None, "nothing changed since");
        recovery.finish_writing();
        assert!(recovery.file("runes").exists());
        doc.dirty = false;
        assert_eq!(recovery.update(&doc), None);
        assert!(!recovery.file("runes").exists());
        drop(recovery);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
