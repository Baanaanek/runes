//! Reading and writing documents, and the errors files can cause.

use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileErrorKind {
    Read,
    Write,
    Damaged(String),
    WrongFormat,
    MissingFormat,
    MissingVersion,
    FutureVersion(u64),
    UnsupportedVersion(u32),
    NoMasters,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileError {
    pub kind: FileErrorKind,
    pub path: PathBuf,
    pub detail: String,
}

impl FileError {
    pub fn read(path: &Path, error: impl std::fmt::Display) -> Self {
        Self {
            kind: FileErrorKind::Read,
            path: path.to_path_buf(),
            detail: error.to_string(),
        }
    }

    pub fn write(path: &Path, error: impl std::fmt::Display) -> Self {
        Self {
            kind: FileErrorKind::Write,
            path: path.to_path_buf(),
            detail: error.to_string(),
        }
    }

    pub fn parse(path: &Path, error: DocumentParseError) -> Self {
        let (kind, detail) = match error {
            DocumentParseError::Damaged(detail) => (FileErrorKind::Damaged(detail.clone()), detail),
            DocumentParseError::WrongFormat => (FileErrorKind::WrongFormat, String::new()),
            DocumentParseError::MissingFormat => (FileErrorKind::MissingFormat, String::new()),
            DocumentParseError::MissingVersion => (FileErrorKind::MissingVersion, String::new()),
            DocumentParseError::FutureVersion(version) => {
                (FileErrorKind::FutureVersion(version), String::new())
            }
            DocumentParseError::UnsupportedVersion(version) => {
                (FileErrorKind::UnsupportedVersion(version), String::new())
            }
            DocumentParseError::NoMasters => (FileErrorKind::NoMasters, String::new()),
        };
        Self {
            kind,
            path: path.to_path_buf(),
            detail,
        }
    }

    pub fn title(&self) -> String {
        crate::i18n::t(if matches!(self.kind, FileErrorKind::Write) {
            "Could not save document"
        } else {
            "Could not open document"
        })
        .to_string()
    }

    pub fn message(&self) -> String {
        match &self.kind {
            FileErrorKind::Read => crate::i18n::t(
                "The file could not be read. Check that it exists and that you have permission to read it.",
            )
            .to_string(),
            FileErrorKind::Write => crate::i18n::t(
                "The file could not be written. Check the folder and its permissions.",
            )
            .to_string(),
            FileErrorKind::Damaged(_) => {
                crate::i18n::t("The file is damaged or incomplete.").to_string()
            }
            FileErrorKind::WrongFormat => {
                crate::i18n::t("This file is not a Runes document.").to_string()
            }
            FileErrorKind::MissingFormat => {
                crate::i18n::t("The file has no Runes format marker.").to_string()
            }
            FileErrorKind::MissingVersion => {
                crate::i18n::t("The file has no Runes format version.").to_string()
            }
            FileErrorKind::FutureVersion(version) => crate::tr!(
                "This document was created with a newer version of Runes (file format {}).",
                version
            ),
            FileErrorKind::UnsupportedVersion(version) => crate::tr!(
                "The file uses an unsupported Runes format version ({}).",
                version
            ),
            FileErrorKind::NoMasters => {
                crate::i18n::t("The document does not contain a valid master.").to_string()
            }
        }
    }

    pub fn detail(&self) -> Option<&str> {
        if self.detail.is_empty() {
            None
        } else {
            Some(&self.detail)
        }
    }

    pub fn path_label(&self) -> &Path {
        &self.path
    }

    pub fn is_save_error(&self) -> bool {
        matches!(self.kind, FileErrorKind::Write)
    }
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message(), self.path.display())?;
        if let Some(detail) = self.detail() {
            write!(f, ": {detail}")?;
        }
        Ok(())
    }
}

impl Document {
    pub fn save_as(&mut self, path: &Path) -> Result<(), FileError> {
        self.end_coalescing();
        let mut stored = self.font.clone();
        stored.sync_sidebearings();
        let json = DocumentFile::wrap_document(stored, self.active_master)
            .to_json()
            .map_err(|error| FileError::write(path, error))?;
        crate::fileio::write_atomically(path, json.as_bytes())
            .map_err(|error| FileError::write(path, error))?;
        self.path = Some(path.to_path_buf());
        self.saved_font = Some(self.font.clone());
        self.dirty = false;
        Ok(())
    }

    pub fn save(&mut self) -> Result<bool, FileError> {
        match self.path.clone() {
            Some(path) => {
                self.save_as(&path)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn open(path: &Path) -> Result<Self, FileError> {
        let text = std::fs::read_to_string(path).map_err(|error| FileError::read(path, error))?;
        let file = DocumentFile::parse(&text).map_err(|error| FileError::parse(path, error))?;
        let mut font = file.font;
        font.repair();
        font.align_components();
        font.sync_sidebearings();
        let mut doc = Self::new(font);
        doc.path = Some(path.to_path_buf());
        doc.active_master = file
            .active_master
            .min(doc.font.masters.len().saturating_sub(1));
        Ok(doc)
    }
}
