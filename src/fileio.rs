//! Native file dialogs behind a small seam.
//!
//! The editor always uses [`FileDialogs::Native`]. Tests swap in
//! [`FileDialogs::Scripted`] so that open/save flows can run without an OS
//! window while still going through the same application code.

use std::path::{Path, PathBuf};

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

    pub fn pick_open(&mut self) -> Option<PathBuf> {
        match self {
            Self::Native => rfd::FileDialog::new()
                .add_filter("Runes File", &["runes"])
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
