//! Native file dialogs behind a small seam.
//!
//! The editor always uses [`FileDialogs::Native`]. Tests swap in
//! [`FileDialogs::Scripted`] so that open/save flows can run without an OS
//! window while still going through the same application code.

use std::path::{Path, PathBuf};

/// Extensions of the files that open as a document.
pub const OPENABLE: [&str; 6] = ["runes", "otf", "ttf", "ttc", "designspace", "glyphs"];

/// Longest file name stem, leaving room for a suffix and an extension.
const MAX_STEM: usize = 200;

/// Turns any text into a file name that Windows, macOS and Linux all accept.
pub fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|ch| {
            if ch.is_control() || "\\/:*?\"<>|".contains(ch) {
                '-'
            } else {
                ch
            }
        })
        .take(MAX_STEM)
        .collect();
    // Windows drops trailing dots and spaces, which would silently rename.
    let cleaned = cleaned.trim().trim_end_matches(['.', ' ']);
    if cleaned.is_empty() {
        return "Untitled".to_string();
    }
    if is_reserved_name(cleaned) || cleaned.starts_with('.') {
        format!("_{cleaned}")
    } else {
        cleaned.to_string()
    }
}

/// Device names that Windows reserves, with or without an extension.
fn is_reserved_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).to_ascii_lowercase();
    matches!(stem.as_str(), "con" | "prn" | "aux" | "nul" | "clock$")
        || (stem.len() == 4
            && (stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.as_bytes()[3].is_ascii_digit())
}

/// A file name stem that no earlier one equals on a case-insensitive disk.
/// `used` collects the lower-case stems handed out so far. `A` and `a` become
/// `A` and `a-2`, so no export overwrites another one.
pub fn unique_file_stem(name: &str, used: &mut std::collections::HashSet<String>) -> String {
    let stem = sanitize_file_name(name);
    if used.insert(stem.to_lowercase()) {
        return stem;
    }
    (2..)
        .map(|number| format!("{stem}-{number}"))
        .find(|candidate| used.insert(candidate.to_lowercase()))
        .unwrap_or(stem)
}

/// File name stem after the UFO 3 "user name to file name" convention, which
/// other tools produce as well: capitals are marked with an underscore.
pub fn ufo_file_stem(name: &str, used: &mut std::collections::HashSet<String>) -> String {
    let mut stem = String::new();
    for (index, ch) in name.chars().enumerate() {
        if index == 0 && ch == '.' {
            stem.push('_');
        } else if ch.is_control() || "\"*+/:<>?[\\]()|\u{7f}".contains(ch) {
            stem.push('_');
        } else {
            stem.push(ch);
            if ch.to_lowercase().next() != Some(ch) {
                stem.push('_');
            }
        }
    }
    let stem: String = stem.chars().take(MAX_STEM).collect();
    let stem: String = stem
        .split('.')
        .map(|part| {
            if is_reserved_name(part) {
                format!("_{part}")
            } else {
                part.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(".");
    let stem = if stem.is_empty() {
        "_".to_string()
    } else {
        stem
    };
    if used.insert(stem.to_lowercase()) {
        return stem;
    }
    (1..)
        .map(|number| format!("{stem}{number:015}"))
        .find(|candidate| used.insert(candidate.to_lowercase()))
        .unwrap_or(stem)
}

/// Writes a file so that a crash or a full disk never leaves a half-written
/// file in place of the previous one.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let temporary = path.with_file_name(name);
    let result = std::fs::File::create(&temporary)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| std::fs::rename(&temporary, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

#[derive(Default, Debug, Clone)]
pub struct DialogPaths {
    pub open: Option<PathBuf>,
    pub save: Option<PathBuf>,
    pub folder: Option<PathBuf>,
    pub image: Option<PathBuf>,
}

pub enum FileDialogs {
    Native,
    Scripted(DialogPaths),
}

impl Default for FileDialogs {
    fn default() -> Self {
        Self::Native
    }
}

impl FileDialogs {
    pub fn scripted() -> Self {
        Self::Scripted(DialogPaths::default())
    }

    /// Queue the result of the next "open" dialog.
    pub fn set_open(&mut self, path: impl Into<PathBuf>) {
        if let Self::Scripted(paths) = self {
            paths.open = Some(path.into());
        }
    }

    /// Queue the result of the next "save as" dialog.
    pub fn set_save(&mut self, path: impl Into<PathBuf>) {
        if let Self::Scripted(paths) = self {
            paths.save = Some(path.into());
        }
    }

    pub fn set_folder(&mut self, path: impl Into<PathBuf>) {
        if let Self::Scripted(paths) = self {
            paths.folder = Some(path.into());
        }
    }

    /// Queue the result of the next image dialog.
    pub fn set_image(&mut self, path: impl Into<PathBuf>) {
        if let Self::Scripted(paths) = self {
            paths.image = Some(path.into());
        }
    }

    /// Picks any file Runes can open.
    pub fn pick_open(&mut self) -> Option<PathBuf> {
        match self {
            Self::Native => rfd::FileDialog::new()
                .add_filter(crate::i18n::t("Fonts and Runes files"), &OPENABLE)
                .add_filter("Runes", &["runes"])
                .pick_file(),
            Self::Scripted(paths) => paths.open.take(),
        }
    }

    pub fn pick_file_with_filter(
        &mut self,
        filter_name: &str,
        extensions: &[&str],
    ) -> Option<PathBuf> {
        match self {
            Self::Native => rfd::FileDialog::new()
                .add_filter(filter_name, extensions)
                .pick_file(),
            Self::Scripted(paths) => paths.open.take(),
        }
    }

    pub fn save_file(&mut self, default_name: &str, start_dir: Option<&Path>) -> Option<PathBuf> {
        self.save_file_with_filter(default_name, start_dir, "Runes File", &["runes"])
    }

    pub fn save_file_with_filter(
        &mut self,
        default_name: &str,
        start_dir: Option<&Path>,
        filter_name: &str,
        extensions: &[&str],
    ) -> Option<PathBuf> {
        match self {
            Self::Native => {
                let mut dialog = rfd::FileDialog::new()
                    .add_filter(filter_name, extensions)
                    .set_file_name(default_name);
                if let Some(dir) = start_dir {
                    dialog = dialog.set_directory(dir);
                }
                dialog.save_file()
            }
            Self::Scripted(paths) => paths.save.take(),
        }
    }

    pub fn pick_folder(&mut self) -> Option<PathBuf> {
        match self {
            Self::Native => rfd::FileDialog::new().pick_folder(),
            Self::Scripted(paths) => paths.folder.take(),
        }
    }

    /// Picks a reference image for the background of the active layer.
    pub fn pick_image(&mut self) -> Option<PathBuf> {
        match self {
            Self::Native => rfd::FileDialog::new()
                .add_filter("Image", &["png", "jpg", "jpeg", "bmp", "webp"])
                .pick_file(),
            Self::Scripted(paths) => paths.image.take(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn file_names_are_valid_on_every_system() {
        assert_eq!(sanitize_file_name("a/b:c"), "a-b-c");
        assert_eq!(sanitize_file_name("  "), "Untitled");
        assert_eq!(sanitize_file_name("CON"), "_CON");
        assert_eq!(sanitize_file_name("com1.alt"), "_com1.alt");
        assert_eq!(sanitize_file_name("Sans."), "Sans");
        assert_eq!(sanitize_file_name(".notdef"), "_.notdef");
    }

    #[test]
    fn stems_stay_distinct_without_case() {
        let mut used = HashSet::new();
        assert_eq!(unique_file_stem("A", &mut used), "A");
        assert_eq!(unique_file_stem("a", &mut used), "a-2");
        assert_eq!(unique_file_stem("a-2", &mut used), "a-2-2");
    }

    #[test]
    fn ufo_stems_follow_the_published_convention() {
        let mut used = HashSet::new();
        for (name, stem) in [
            ("a", "a"),
            ("A", "A_"),
            ("AE", "A_E_"),
            (".notdef", "_notdef"),
            ("con", "_con"),
            ("alt.con", "alt._con"),
            ("a_", "a_000000000000001"),
        ] {
            assert_eq!(ufo_file_stem(name, &mut used), stem, "{name}");
        }
    }
}
