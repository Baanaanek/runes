//! The versioned file wrapper around a font.

use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentParseError {
    Damaged(String),
    WrongFormat,
    MissingFormat,
    MissingVersion,
    FutureVersion(u64),
    UnsupportedVersion(u32),
    NoMasters,
}

impl std::fmt::Display for DocumentParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use crate::i18n::t;
        let text = match self {
            Self::Damaged(detail) => {
                crate::tr!("The document is damaged or incomplete: {}", detail)
            }
            Self::WrongFormat => t("This file is not a Runes document.").to_string(),
            Self::MissingFormat => t("The file has no Runes format marker.").to_string(),
            Self::MissingVersion => t("The file has no Runes format version.").to_string(),
            Self::FutureVersion(version) => crate::tr!(
                "This document was created with a newer version of Runes (file format {}).",
                version
            ),
            Self::UnsupportedVersion(version) => {
                crate::tr!(
                    "The file uses an unsupported Runes format version ({}).",
                    version
                )
            }
            Self::NoMasters => t("The document does not contain a valid master.").to_string(),
        };
        f.write_str(&text)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentFile {
    pub format: String,
    pub format_version: u32,
    /// Master selected when the project was saved. Older files default to the
    /// first master; the value is clamped while opening if the master list is
    /// shorter than the stored index.
    #[serde(default)]
    pub active_master: usize,
    pub font: Font,
}

impl DocumentFile {
    pub fn wrap(font: Font) -> Self {
        Self::wrap_document(font, 0)
    }

    pub fn wrap_document(font: Font, active_master: usize) -> Self {
        Self {
            format: "runes-document".to_string(),
            format_version: FORMAT_VERSION,
            active_master,
            font,
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    /// Parses the container header before the font body. This keeps a future
    /// version error understandable even when that version changed the shape
    /// of the font payload.
    pub fn parse(text: &str) -> Result<Self, DocumentParseError> {
        let value: serde_json::Value = serde_json::from_str(text)
            .map_err(|error| DocumentParseError::Damaged(error.to_string()))?;
        let object = value
            .as_object()
            .ok_or_else(|| DocumentParseError::Damaged("top-level JSON is not an object".into()))?;
        match object.get("format") {
            Some(serde_json::Value::String(format)) if format == "runes-document" => {}
            Some(_) => return Err(DocumentParseError::WrongFormat),
            None => return Err(DocumentParseError::MissingFormat),
        }
        let version = object
            .get("format_version")
            .ok_or(DocumentParseError::MissingVersion)?
            .as_u64()
            .ok_or_else(|| {
                DocumentParseError::Damaged("format_version is not an integer".into())
            })?;
        if version > FORMAT_VERSION as u64 {
            return Err(DocumentParseError::FutureVersion(version));
        }
        if version == 0 {
            return Err(DocumentParseError::UnsupportedVersion(0));
        }
        let file: DocumentFile = serde_json::from_value(value)
            .map_err(|error| DocumentParseError::Damaged(error.to_string()))?;
        if file.font.masters.is_empty() {
            return Err(DocumentParseError::NoMasters);
        }
        if !file.font.units_per_em.is_finite() || file.font.units_per_em <= 0.0 {
            return Err(DocumentParseError::Damaged(
                "units_per_em must be a positive finite number".into(),
            ));
        }
        Ok(file)
    }

    pub fn from_json(text: &str) -> Result<Font, String> {
        Self::parse(text)
            .map(|file| file.font)
            .map_err(|error| error.to_string())
    }
}
