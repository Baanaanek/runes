//! Recent documents and persisted preferences.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The two workspaces shown in the application switcher. This is a per-user
/// preference, not project data: a `.runes` file always keeps its full font.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkspaceMode {
    #[default]
    Runes,
    Lite,
}

impl WorkspaceMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Runes => crate::i18n::t("Runes"),
            Self::Lite => crate::i18n::t("Runes Lite"),
        }
    }

    pub fn is_lite(self) -> bool {
        matches!(self, Self::Lite)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RecentDoc {
    pub path: PathBuf,
    pub name: String,
    /// Seconds since the Unix epoch.
    pub opened_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preferences {
    #[serde(default)]
    pub recent: Vec<RecentDoc>,
    #[serde(default = "default_true")]
    pub show_start_window: bool,
    #[serde(default = "default_node_size")]
    pub node_size: f32,
    /// Interface language. German is the default.
    #[serde(default)]
    pub language: crate::i18n::Lang,
    /// Full editor or the reduced Runes Lite workspace.
    #[serde(default)]
    pub workspace: WorkspaceMode,
    /// Whether preferences may touch the disk. Tests disable this.
    #[serde(skip)]
    pub persist: bool,
}

fn default_true() -> bool {
    true
}

fn default_node_size() -> f32 {
    1.0
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            recent: Vec::new(),
            show_start_window: true,
            node_size: 1.0,
            language: crate::i18n::Lang::De,
            workspace: WorkspaceMode::Runes,
            persist: true,
        }
    }
}

pub fn app_data_dir() -> PathBuf {
    // Portable mode / test isolation.
    if let Ok(dir) = std::env::var("RUNES_DATA_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    if cfg!(windows) {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("Runes");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config").join("runes");
    }
    PathBuf::from(".runes")
}

fn preferences_path() -> PathBuf {
    app_data_dir().join("preferences.json")
}

impl Preferences {
    pub fn load() -> Self {
        let path = preferences_path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        let mut prefs: Self = serde_json::from_str(&text).unwrap_or_default();
        prefs.recent.retain(|entry| !is_legacy_sample(entry));
        prefs
    }

    pub fn save(&self) {
        if !self.persist {
            return;
        }
        let dir = app_data_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir.join("preferences.json"), text);
        }
    }

    pub fn touch(&mut self, path: &Path, name: &str) {
        let path = path.to_path_buf();
        self.recent.retain(|entry| entry.path != path);
        self.recent.insert(
            0,
            RecentDoc {
                path,
                name: name.to_string(),
                opened_at: now_secs(),
            },
        );
        self.recent.truncate(12);
        self.save();
    }

    pub fn forget(&mut self, path: &Path) {
        self.recent.retain(|entry| entry.path != path);
        self.save();
    }
}

/// The old first-run sample is gone; drop its recent entry without touching a
/// file the user may have edited.
fn is_legacy_sample(entry: &RecentDoc) -> bool {
    entry.name == "Runes Sans"
        || entry
            .path
            .file_name()
            .map(|name| name == "Runes Sans.runes")
            .unwrap_or(false)
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// "Today, 13:36" style date for the start window.
pub fn relative_time(then: u64) -> String {
    let now = now_secs();
    if now < then {
        return crate::i18n::t("Just now").to_string();
    }
    let delta = now - then;
    if delta < 90 {
        return crate::i18n::t("Just now").to_string();
    }
    if delta < 60 * 60 {
        return crate::tr!("{} min ago", delta / 60);
    }
    let date = civil_from_days((then / 86_400) as i64);
    let now_date = civil_from_days((now / 86_400) as i64);
    let time = format!("{:02}:{:02}", (then % 86_400) / 3600, (then % 60) as u64);
    let _ = time;
    let carrots = (then % 86_400) / 3600;
    let minutes = (then % 3600) / 60;
    if date == now_date {
        format!("{}, {:02}:{:02}", crate::i18n::t("Today"), carrots, minutes)
    } else if now_date.1 == date.1 && now_date.0 == date.0 && now_date.2 - date.2 == 1 {
        format!("{}, {:02}:{:02}", crate::i18n::t("Yesterday"), carrots, minutes)
    } else {
        format!("{:04}-{:02}-{:02}", date.0, date.1, date.2)
    }
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_000), (2024, 10, 4));
    }

    #[test]
    fn relative_time_formats() {
        crate::i18n::set_lang(crate::i18n::Lang::En);
        let now = now_secs();
        assert_eq!(relative_time(now), "Just now");
        assert!(relative_time(now.saturating_sub(7200)).starts_with("Today"));
        crate::i18n::set_lang(crate::i18n::Lang::De);
        assert_eq!(relative_time(now), "Gerade eben");
        assert!(relative_time(now.saturating_sub(7200)).starts_with("Heute"));
    }

    #[test]
    fn language_preference_roundtrips() {
        let mut prefs = Preferences::default();
        assert_eq!(prefs.language, crate::i18n::Lang::De);
        prefs.language = crate::i18n::Lang::En;
        let json = serde_json::to_string(&prefs).unwrap();
        let back: Preferences = serde_json::from_str(&json).unwrap();
        assert_eq!(back.language, crate::i18n::Lang::En);

        // Older preference files have no language field and use German.
        let old = r#"{"recent":[],"show_start_window":true,"node_size":1.0}"#;
        let parsed: Preferences = serde_json::from_str(old).unwrap();
        assert_eq!(parsed.language, crate::i18n::Lang::De);

        // Files from the palette era still load; their obsolete palette keys
        // are ignored now that Runes has one fixed appearance.
        let legacy = r#"{"language":"en","palette":"orange","palette_selected":true}"#;
        let parsed: Preferences = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.language, crate::i18n::Lang::En);
        assert!(parsed.show_start_window);
    }

    #[test]
    fn workspace_preference_roundtrips_and_old_files_use_runes() {
        let mut prefs = Preferences::default();
        assert_eq!(prefs.workspace, WorkspaceMode::Runes);
        prefs.workspace = WorkspaceMode::Lite;
        let json = serde_json::to_string(&prefs).unwrap();
        let back: Preferences = serde_json::from_str(&json).unwrap();
        assert_eq!(back.workspace, WorkspaceMode::Lite);

        let old = r#"{"recent":[],"show_start_window":true,"node_size":1.0}"#;
        let parsed: Preferences = serde_json::from_str(old).unwrap();
        assert_eq!(parsed.workspace, WorkspaceMode::Runes);
    }

    #[test]
    fn legacy_sample_recent_entry_is_recognized() {
        let entry = RecentDoc {
            path: PathBuf::from("C:/tmp/Runes Sans.runes"),
            name: "Runes Sans".to_string(),
            opened_at: 0,
        };
        assert!(is_legacy_sample(&entry));
        let other = RecentDoc {
            path: PathBuf::from("C:/tmp/MyFont.runes"),
            name: "MyFont".to_string(),
            opened_at: 0,
        };
        assert!(!is_legacy_sample(&other));
    }

    #[test]
    fn preferences_roundtrip() {
        let mut prefs = Preferences::default();
        prefs.touch(Path::new("C:/tmp/Test.runes"), "Test");
        assert_eq!(prefs.recent.len(), 1);
        prefs.forget(Path::new("C:/tmp/Test.runes"));
        assert!(prefs.recent.is_empty());
    }
}
