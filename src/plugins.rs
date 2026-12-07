//! Local Python plug-ins.
//!
//! Scripts live in `<app data>/plugins`. Runes writes the current document to a
//! temporary JSON file, runs the script with that file and an output path, then
//! loads the font the script wrote back. The protocol deliberately uses the
//! same versioned document wrapper as `.runes` files, so a plug-in author can
//! save a project, edit it and return it unchanged.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::i18n::{t, tn};
use crate::model::{DocumentFile, DocumentParseError, Font};
use crate::store::app_data_dir;
use crate::tr;

/// A script that takes longer is stopped, because the editor waits for it.
const TIME_LIMIT: Duration = Duration::from_secs(120);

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
            self.error = Some(tr!("Could not create {}: {}", self.dir.display(), error));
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
            t("Put a .py file in the plug-in folder, then reload.").to_string()
        } else {
            let count = self.scripts.len();
            tr!(tn(count, "{} plug-in", "{} plug-ins"), count)
        };
    }

    pub fn selected_script(&self) -> Option<&PluginInfo> {
        self.scripts.get(self.selected?)
    }
}

fn scan_plugins(dir: &Path) -> Result<Vec<PluginInfo>, String> {
    let mut scripts = Vec::new();
    let entries =
        fs::read_dir(dir).map_err(|error| tr!("Could not read {}: {}", dir.display(), error))?;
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

pub fn run_script(
    font: &Font,
    active_master: usize,
    script: &Path,
    python: &str,
) -> Result<PluginResult, String> {
    if !script.is_file() {
        return Err(tr!("Plug-in not found: {}", script.display()));
    }
    let python = python.trim();
    if python.is_empty() {
        return Err(t("No Python command configured.").to_string());
    }
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("runes-plugin-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&dir)
        .map_err(|error| tr!("Could not create {}: {}", dir.display(), error))?;
    let document = DocumentFile::wrap_document(font.clone(), active_master);
    let result = run_in(&dir, &document, script, python, TIME_LIMIT);
    let _ = fs::remove_dir_all(&dir);
    result
}

fn run_in(
    dir: &Path,
    document: &DocumentFile,
    script: &Path,
    python: &str,
    limit: Duration,
) -> Result<PluginResult, String> {
    let input = dir.join("font.json");
    let output = dir.join("result.json");
    let log_path = dir.join("log.txt");
    let failed = |error: std::io::Error| tr!("The plug-in could not be prepared: {}", error);
    fs::write(&input, document.to_json()?).map_err(failed)?;
    // The messages go to a file. A pipe nobody reads would block the script.
    let log_file = fs::File::create(&log_path).map_err(failed)?;
    let mut command = Command::new(python);
    command
        .arg(script)
        .arg(&input)
        .arg(&output)
        .env("RUNES_INPUT", &input)
        .env("RUNES_OUTPUT", &output)
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stdout(log_file.try_clone().map_err(failed)?)
        .stderr(log_file);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .spawn()
        .map_err(|error| tr!("Could not start {}: {}", python, error))?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(failed)? {
            break status;
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(tr!(
                "The plug-in was stopped after {} seconds.",
                limit.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    let log = String::from_utf8_lossy(&fs::read(&log_path).unwrap_or_default())
        .trim()
        .to_string();
    if !status.success() {
        return Err(
            format!("{}\n{log}", tr!("The plug-in failed ({}).", status))
                .trim_end()
                .to_string(),
        );
    }
    if !output.is_file() {
        return Err(t("The plug-in did not write its output file.").to_string());
    }
    let text = fs::read_to_string(&output)
        .map_err(|error| tr!("The plug-in output could not be read: {}", error))?;
    Ok(PluginResult {
        font: parse_plugin_output(&text)?,
        log,
    })
}

pub fn parse_plugin_output(text: &str) -> Result<Font, String> {
    let font: Font = match DocumentFile::parse(text) {
        Ok(file) => file.font,
        // Only text without a document header can be a bare font. Any other
        // error is the reason the document was refused and must stay visible.
        Err(DocumentParseError::MissingFormat) => serde_json::from_str(text)
            .map_err(|error| tr!("The plug-in output is not valid: {}", error))?,
        Err(DocumentParseError::NoMasters) => return Err(no_master()),
        Err(error) => return Err(error.to_string()),
    };
    if font.masters.is_empty() {
        return Err(no_master());
    }
    if !font.units_per_em.is_finite() || font.units_per_em <= 0.0 {
        return Err(t("The plug-in returned a font without valid units per em.").to_string());
    }
    Ok(font)
}

fn no_master() -> String {
    t("The plug-in returned a font without a master.").to_string()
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
    fn errors_of_the_document_wrapper_stay_visible() {
        let wrapped = DocumentFile::wrap(build_demo_font()).to_json().unwrap();
        let edited = |edit: &dyn Fn(&mut serde_json::Value)| {
            let mut value: serde_json::Value = serde_json::from_str(&wrapped).unwrap();
            edit(&mut value);
            parse_plugin_output(&value.to_string()).unwrap_err()
        };
        let newer = edited(&|value| value["format_version"] = 999.into());
        assert_eq!(newer, DocumentParseError::FutureVersion(999).to_string());
        let empty = edited(&|value| value["font"]["masters"] = serde_json::json!([]));
        assert_eq!(empty, no_master());
        let mut bare = build_demo_font();
        bare.masters.clear();
        let bare = parse_plugin_output(&serde_json::to_string(&bare).unwrap());
        assert_eq!(bare.unwrap_err(), no_master());
    }

    /// Needs Python, which is not part of the toolchain; without it the test
    /// only checks that the missing program is reported.
    #[test]
    fn scripts_edit_the_font_and_cannot_hang_the_editor() {
        let dir = std::env::temp_dir().join(format!("runes-plugin-run-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let script = dir.join("rename.py");
        let code = [
            "import json, sys",
            "data = json.load(open(sys.argv[1], encoding='utf-8'))",
            "data['font']['family_name'] = 'Edited'",
            "json.dump(data, open(sys.argv[2], 'w', encoding='utf-8'))",
            "print('x' * 200000)",
        ];
        fs::write(&script, code.join("\n")).unwrap();
        let font = build_demo_font();
        assert!(run_script(&font, 0, &script, "runes-no-such-program").is_err());
        let python = python_command();
        let available = Command::new(&python).arg("--version").output();
        if available.is_ok_and(|output| output.status.success()) {
            let result = run_script(&font, 0, &script, &python).unwrap();
            assert_eq!(result.font.family_name, "Edited");
            assert_eq!(result.log.len(), 200_000);
            fs::write(&script, "while True: pass").unwrap();
            let document = DocumentFile::wrap(font);
            let limit = Duration::from_millis(300);
            assert!(run_in(&dir, &document, &script, &python, limit).is_err());
        }
        let _ = fs::remove_dir_all(&dir);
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
