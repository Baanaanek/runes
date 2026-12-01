//! Local Python plug-ins.
//!
//! Scripts live in `<app data>/plugins`. Runes writes the current document to a
//! temporary JSON file, runs the script with that file and an output path, then
//! loads the font the script wrote back. The protocol deliberately uses the
//! same versioned document wrapper as `.runes` files, so a plug-in author can
//! save a project, edit it and return it unchanged.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::{DocumentFile, Font};
use crate::store::app_data_dir;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginInfo {
    pub path: PathBuf,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct PluginsState {
    pub dir: PathBuf,
    pub python: String,
    pub scripts: Vec<PluginInfo>,
    pub selected: Option<usize>,
    pub status: String,
    pub error: Option<String>,
    pub log: String,
}

impl Default for PluginsState {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginsState {
    pub fn new() -> Self {
        let mut state = Self {
            dir: app_data_dir().join("plugins"),
            python: python_command(),
            scripts: Vec::new(),
            selected: None,
            status: String::new(),
            error: None,
            log: String::new(),
        };
        state.reload();
        state
    }

    pub fn reload(&mut self) {
        self.error = None;
        if let Err(error) = fs::create_dir_all(&self.dir) {
            self.error = Some(format!("Cannot create {}: {error}", self.dir.display()));
            self.scripts.clear();
            return;
        }
        let scripts = match scan_plugins(&self.dir) {
            Ok(scripts) => scripts,
            Err(error) => {
                self.error = Some(error);
                Vec::new()
            }
        };
        if self
            .selected
            .map(|index| index >= scripts.len())
            .unwrap_or(true)
        {
            self.selected = (!scripts.is_empty()).then_some(0);
        }
        self.scripts = scripts;
        self.status = if self.scripts.is_empty() {
            "Put a .py file in the plug-in folder, then reload.".to_string()
        } else {
            format!(
                "{} {}",
                self.scripts.len(),
                if self.scripts.len() == 1 {
                    "plug-in"
                } else {
                    "plug-ins"
                }
            )
        };
    }

    pub fn selected_script(&self) -> Option<&PluginInfo> {
        self.scripts.get(self.selected?)
    }
}

fn scan_plugins(dir: &Path) -> Result<Vec<PluginInfo>, String> {
    let mut scripts = Vec::new();
    let entries = fs::read_dir(dir).map_err(|error| format!("Cannot read {}: {error}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("py") {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("plugin")
            .to_string();
        scripts.push(PluginInfo { path, name });
    }
    scripts.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(scripts)
}

pub struct PluginResult {
    pub font: Font,
    pub log: String,
}

/// Runs `script` against `font` and returns the edited font. The script receives
/// the input path as its first argument and the output path as its second; the
/// same paths are also available as `RUNES_INPUT` and `RUNES_OUTPUT`.
pub fn run_script(font: &Font, script: &Path, python: &str) -> Result<PluginResult, String> {
    if !script.is_file() {
        return Err(format!("Plug-in not found: {}", script.display()));
    }
    let python = python.trim();
    if python.is_empty() {
        return Err("No Python command configured.".to_string());
    }
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("runes-plugin-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|error| format!("Cannot create plug-in temp folder: {error}"))?;
    let input = dir.join("font.json");
    let output = dir.join("result.json");
    let document = DocumentFile::wrap(font.clone());
    fs::write(
        &input,
        document
            .to_json()
            .map_err(|error| format!("Cannot write plug-in input: {error}"))?,
    )
    .map_err(|error| format!("Cannot write plug-in input: {error}"))?;

    let result = Command::new(python)
        .arg(script)
        .arg(&input)
        .arg(&output)
        .env("RUNES_INPUT", &input)
        .env("RUNES_OUTPUT", &output)
        .output()
        .map_err(|error| format!("Cannot start {python}: {error}"))?;

    let mut log = String::from_utf8_lossy(&result.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&result.stderr).trim().to_string();
    if !stderr.is_empty() {
        if !log.is_empty() {
            log.push('\n');
        }
        log.push_str(&stderr);
    }
    if !result.status.success() {
        let _ = fs::remove_dir_all(&dir);
        return Err(if log.is_empty() {
            format!("Plug-in failed with {}.", result.status)
        } else {
            format!("Plug-in failed with {}:\n{log}", result.status)
        });
    }
    if !output.is_file() {
        let _ = fs::remove_dir_all(&dir);
        return Err("Plug-in did not write its output file.".to_string());
    }
    let text = fs::read_to_string(&output)
        .map_err(|error| format!("Cannot read plug-in output: {error}"))?;
    let _ = fs::remove_dir_all(&dir);
    let font = parse_plugin_output(&text)?;
    Ok(PluginResult { font, log })
}

/// Accepts either a full document wrapper or a bare font object. This makes
/// short scripts possible while keeping `.runes` compatibility.
pub fn parse_plugin_output(text: &str) -> Result<Font, String> {
    if let Ok(font) = DocumentFile::from_json(text) {
        return Ok(font);
    }
    let font: Font =
        serde_json::from_str(text).map_err(|error| format!("Invalid plug-in output: {error}"))?;
    if font.masters.is_empty() {
        return Err("Plug-in returned a font without a master.".to_string());
    }
    Ok(font)
}

pub fn python_command() -> String {
    if let Ok(command) = std::env::var("RUNES_PYTHON") {
        if !command.trim().is_empty() {
            return command;
        }
    }
    if cfg!(windows) {
        "py".to_string()
    } else {
        "python3".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_font;

    #[test]
    fn plugin_output_accepts_wrapped_and_bare_fonts() {
        let font = build_demo_font();
        let wrapped = DocumentFile::wrap(font.clone()).to_json().unwrap();
        assert_eq!(parse_plugin_output(&wrapped).unwrap(), font);
        let bare = serde_json::to_string(&font).unwrap();
        assert_eq!(parse_plugin_output(&bare).unwrap(), font);
        assert!(parse_plugin_output("{}").is_err());
    }

    #[test]
    fn plugin_state_discovers_python_files() {
        let dir = std::env::temp_dir().join(format!(
            "runes-plugin-scan-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("outline.py"), "pass").unwrap();
        fs::write(dir.join("notes.txt"), "not a plug-in").unwrap();
        let scripts = scan_plugins(&dir).unwrap();
        assert_eq!(scripts.len(), 1);
        assert_eq!(scripts[0].name, "outline");
        let _ = fs::remove_dir_all(&dir);
    }
}
