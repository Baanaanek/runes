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
    /// Whether the start window offers the sample font. The user can remove
    /// its card and bring it back in the preferences.
    #[serde(default = "default_true")]
    pub show_sample: bool,
    #[serde(default = "default_node_size")]
    pub node_size: f32,
    /// Interface language. German is the default.
    #[serde(default)]
    pub language: crate::i18n::Lang,
    /// Whether the Font View shows rune names in the interface language
    /// ("a Trema") instead of production names ("adieresis").
    #[serde(default = "default_true")]
    pub localized_rune_names: bool,
    #[serde(default)]
    pub appearance: crate::theme::Appearance,
    /// Whether Runes looks for a newer release when it starts.
    #[serde(default = "default_true")]
    pub check_for_updates: bool,
    /// Full editor or the reduced Runes Lite workspace.
    #[serde(default)]
    pub workspace: WorkspaceMode,
    /// Whether the side panels of the font and edit views are shown.
    #[serde(default = "default_true")]
    pub show_sidebar: bool,
    #[serde(default = "default_true")]
    pub show_inspector: bool,
    /// Whether preferences may touch the disk. Only `load` turns this on, so
    /// preferences built in tests never overwrite the user's file.
    #[serde(skip)]
    pub persist: bool,
    /// The folder the preferences were loaded from and are saved to.
    #[serde(skip)]
    dir: Option<PathBuf>,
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
            show_sample: true,
            node_size: 1.0,
            language: crate::i18n::Lang::De,
            localized_rune_names: true,
            appearance: crate::theme::Appearance::System,
            check_for_updates: true,
            workspace: WorkspaceMode::Runes,
            show_sidebar: true,
            show_inspector: true,
            persist: false,
            dir: None,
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

const PREFERENCES_FILE: &str = "preferences.json";

impl Preferences {
    /// The user's preferences. Changes to them are saved back.
    pub fn load() -> Self {
        Self::load_from(&app_data_dir())
    }

    /// Preferences stored in `dir`; later saves write there again. A missing
    /// or damaged file gives the defaults.
    pub fn load_from(dir: &Path) -> Self {
        let mut prefs: Self = std::fs::read_to_string(dir.join(PREFERENCES_FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        prefs.recent.retain(|entry| !is_legacy_sample(entry));
        // `persist` is not part of the file, so deserializing left it off.
        prefs.persist = true;
        prefs.dir = Some(dir.to_path_buf());
        prefs
    }

    pub fn save(&self) {
        if !self.persist {
            return;
        }
        let dir = self.dir.clone().unwrap_or_else(app_data_dir);
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = crate::fileio::write_atomically(&dir.join(PREFERENCES_FILE), text.as_bytes());
        }
    }

    pub fn touch(&mut self, path: &Path, name: &str) {
        // An absolute path still opens after the working folder changed, e.g.
        // for a file that was passed on the command line.
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        self.recent.retain(|entry| !same_path(&entry.path, &path));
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
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        self.recent.retain(|entry| !same_path(&entry.path, &path));
        self.save();
    }
}

/// Windows paths name the same file regardless of letter case and slashes.
fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        let key = |path: &Path| path.to_string_lossy().replace('/', "\\").to_lowercase();
        key(a) == key(b)
    } else {
        a == b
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

pub fn relative_time(then: u64) -> String {
    let local = |seconds: u64| {
        let seconds = i64::try_from(seconds).ok()?;
        let time = chrono::DateTime::from_timestamp(seconds, 0)?;
        Some(time.with_timezone(&chrono::Local).naive_local())
    };
    match (local(then), local(now_secs())) {
        (Some(then), Some(now)) => relative_label(then, now),
        _ => String::new(),
    }
}

/// Both times are local, because "yesterday" is a matter of the calendar on
/// the wall and not of UTC.
fn relative_label(then: chrono::NaiveDateTime, now: chrono::NaiveDateTime) -> String {
    use crate::i18n::t;
    let passed = now.signed_duration_since(then);
    let days = now.date().signed_duration_since(then.date()).num_days();
    if passed.num_seconds() < 90 {
        t("Just now").to_string()
    } else if passed.num_minutes() < 60 {
        crate::tr!("{} min ago", passed.num_minutes())
    } else if days == 0 {
        format!("{}, {}", t("Today"), then.format("%H:%M"))
    } else if days == 1 {
        format!("{}, {}", t("Yesterday"), then.format("%H:%M"))
    } else {
        let pattern = match crate::i18n::lang() {
            crate::i18n::Lang::De => "%d.%m.%Y",
            crate::i18n::Lang::En => "%Y-%m-%d",
            crate::i18n::Lang::Nl => "%d-%m-%Y",
        };
        then.format(pattern).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_times_follow_the_local_calendar() {
        let time =
            |text: &str| chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M").unwrap();
        let label = |then: &str, now: &str| relative_label(time(then), time(now));
        crate::i18n::set_lang(crate::i18n::Lang::En);
        assert_eq!(label("2026-05-04 10:00", "2026-05-04 10:01"), "Just now");
        assert_eq!(label("2026-05-04 10:00", "2026-05-04 09:00"), "Just now");
        assert_eq!(label("2026-05-04 23:50", "2026-05-05 00:20"), "30 min ago");
        assert_eq!(
            label("2026-05-04 00:30", "2026-05-04 23:50"),
            "Today, 00:30"
        );
        assert_eq!(
            label("2026-05-04 00:30", "2026-05-05 23:50"),
            "Yesterday, 00:30"
        );
        // The day before the first of a month or year is still yesterday.
        assert_eq!(
            label("2026-04-30 18:05", "2026-05-01 08:00"),
            "Yesterday, 18:05"
        );
        assert_eq!(
            label("2025-12-31 18:05", "2026-01-01 08:00"),
            "Yesterday, 18:05"
        );
        assert_eq!(label("2026-04-01 18:05", "2026-05-02 08:00"), "2026-04-01");
        crate::i18n::set_lang(crate::i18n::Lang::De);
        assert_eq!(
            label("2025-12-31 18:05", "2026-01-01 08:00"),
            "Gestern, 18:05"
        );
        assert_eq!(label("2025-12-30 18:05", "2026-01-01 08:00"), "30.12.2025");
        assert_eq!(relative_time(now_secs()), "Gerade eben");
        assert_eq!(relative_time(u64::MAX), "");
        crate::i18n::set_lang(crate::i18n::Lang::Nl);
        assert_eq!(
            label("2025-12-31 18:05", "2026-01-01 08:00"),
            "Gisteren, 18:05"
        );
        assert_eq!(label("2025-12-30 18:05", "2026-01-01 08:00"), "30-12-2025");
        assert_eq!(
            label("2026-05-04 23:50", "2026-05-05 00:20"),
            "30 min. geleden"
        );
        crate::i18n::set_lang(crate::i18n::Lang::De);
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
        // Readable rune names are on unless switched off.
        assert!(parsed.localized_rune_names);
        let off: Preferences = serde_json::from_str(r#"{"localized_rune_names":false}"#).unwrap();
        assert!(!off.localized_rune_names);

        // Files from the palette era still load; their obsolete palette keys
        // are ignored now that Runes has one fixed appearance.
        let legacy = r#"{"language":"en","palette":"orange","palette_selected":true}"#;
        let parsed: Preferences = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.language, crate::i18n::Lang::En);
        assert!(parsed.show_start_window);

        // Dutch is stored as "nl" and comes back.
        prefs.language = crate::i18n::Lang::Nl;
        let json = serde_json::to_string(&prefs).unwrap();
        assert!(json.contains(r#""language":"nl""#));
        let back: Preferences = serde_json::from_str(&json).unwrap();
        assert_eq!(back.language, crate::i18n::Lang::Nl);
        let dutch: Preferences = serde_json::from_str(r#"{"language":"nl"}"#).unwrap();
        assert_eq!(dutch.language, crate::i18n::Lang::Nl);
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
        assert!(
            !prefs.persist,
            "preferences built in code never write to the profile"
        );
        prefs.touch(Path::new("C:/tmp/Test.runes"), "Test");
        assert_eq!(prefs.recent.len(), 1);
        prefs.forget(Path::new("C:/tmp/Test.runes"));
        assert!(prefs.recent.is_empty());
    }

    /// A fresh folder for one test, never the user's profile.
    fn scratch_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "runes-prefs-{}-{}-{name}",
            std::process::id(),
            now_secs()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn settings_survive_a_restart_and_keep_being_saved() {
        let dir = scratch_dir("restart");
        // First launch: no file yet.
        let mut prefs = Preferences::load_from(&dir);
        assert_eq!(prefs.appearance, crate::theme::Appearance::System);
        prefs.appearance = crate::theme::Appearance::Dark;
        prefs.language = crate::i18n::Lang::En;
        prefs.workspace = WorkspaceMode::Lite;
        prefs.show_start_window = false;
        prefs.node_size = 1.4;
        prefs.save();

        // Second launch reads the file back.
        let mut prefs = Preferences::load_from(&dir);
        assert_eq!(prefs.appearance, crate::theme::Appearance::Dark);
        assert_eq!(prefs.language, crate::i18n::Lang::En);
        assert_eq!(prefs.workspace, WorkspaceMode::Lite);
        assert!(!prefs.show_start_window);
        assert_eq!(prefs.node_size, 1.4);

        // Changes made after a launch that found a file are saved too.
        prefs.appearance = crate::theme::Appearance::System;
        prefs.save();
        let prefs = Preferences::load_from(&dir);
        assert_eq!(prefs.appearance, crate::theme::Appearance::System);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recent_documents_are_saved_deduplicated_capped_and_reloaded() {
        let dir = scratch_dir("recent");
        let mut prefs = Preferences::load_from(&dir);
        let first = dir.join("First.runes");
        prefs.touch(&first, "First");
        prefs.touch(&dir.join("Second.glyphs"), "Second");
        // The same file again, spelled differently on Windows, moves to the top.
        let again = if cfg!(windows) {
            PathBuf::from(first.to_string_lossy().to_uppercase())
        } else {
            first.clone()
        };
        prefs.touch(&again, "First");
        let names: Vec<&str> = prefs
            .recent
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(names, ["First", "Second"]);

        let restarted = Preferences::load_from(&dir);
        let names: Vec<&str> = restarted
            .recent
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(
            names,
            ["First", "Second"],
            "recent documents survive a restart"
        );
        assert!(restarted
            .recent
            .iter()
            .all(|entry| entry.path.is_absolute()));

        let mut prefs = restarted;
        for index in 0..20 {
            prefs.touch(
                &dir.join(format!("Font {index}.runes")),
                &format!("Font {index}"),
            );
        }
        assert_eq!(prefs.recent.len(), 12);
        assert_eq!(prefs.recent[0].name, "Font 19");
        prefs.forget(&dir.join("Font 19.runes"));
        assert_eq!(Preferences::load_from(&dir).recent[0].name, "Font 18");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn damaged_preferences_fall_back_to_defaults_and_are_repaired() {
        let dir = scratch_dir("damaged");
        std::fs::write(dir.join(PREFERENCES_FILE), "{ not json").unwrap();
        let mut prefs = Preferences::load_from(&dir);
        assert_eq!(prefs.appearance, crate::theme::Appearance::System);
        prefs.appearance = crate::theme::Appearance::Dark;
        prefs.save();
        assert_eq!(
            Preferences::load_from(&dir).appearance,
            crate::theme::Appearance::Dark
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
