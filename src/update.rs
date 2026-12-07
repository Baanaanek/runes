//! Looks for a newer Runes release on GitHub and installs it.
//!
//! The check reads the latest release from the GitHub API. On Windows the
//! installer of that release is downloaded to the temporary folder and, once
//! the user agrees, started in silent mode after Runes has closed; the setup
//! updates the installation in place and starts Runes again. Elsewhere the
//! release page opens in the browser.
//!
//! Network access goes through the system's `curl` (part of Windows 10 and
//! later and of every common Linux distribution), so Runes needs no TLS stack
//! of its own. Only HTTPS is allowed, also for redirects.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use eframe::egui;

/// The GitHub repository releases are read from.
pub const REPOSITORY: &str = "Baanaanek/runes";
/// Page of the latest release, for systems without an installer.
pub const RELEASES_PAGE: &str = "https://github.com/Baanaanek/runes/releases/latest";
const LATEST_API: &str = "https://api.github.com/repos/Baanaanek/runes/releases/latest";
/// Installers are only downloaded from the release assets of this repository.
const DOWNLOAD_PREFIX: &str = "https://github.com/Baanaanek/runes/releases/download/";

/// A version number `major.minor.patch`; tags may start with `v`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u64, pub u64, pub u64);

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().trim_start_matches(['v', 'V']);
        // Pre-release and build suffixes (`1.2.0-beta`) are not offered.
        if text.contains(['-', '+']) {
            return None;
        }
        let mut parts = text.split('.').map(|part| part.parse::<u64>().ok());
        let major = parts.next()??;
        let minor = parts.next().unwrap_or(Some(0))?;
        let patch = parts.next().unwrap_or(Some(0))?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self(major, minor, patch))
    }

    /// The numeric version of this build: `1.2.0` for `1.2.0-beta.1`.
    pub fn current() -> Self {
        let text = env!("CARGO_PKG_VERSION");
        let base = text.split(['-', '+']).next().unwrap_or(text);
        Self::parse(base).expect("the package version starts with major.minor.patch")
    }

    /// Whether this build is a pre-release (`1.2.0-beta.1`).
    pub fn current_is_prerelease() -> bool {
        is_prerelease(env!("CARGO_PKG_VERSION"))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// The Windows installer attached to a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installer {
    pub name: String,
    pub url: String,
    pub size: u64,
}

/// The latest published release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// The release page with its notes.
    pub page: String,
    pub installer: Option<Installer>,
}

/// Whether a version string is a pre-release. Build metadata after `+` changes
/// nothing about the version and is not one.
fn is_prerelease(text: &str) -> bool {
    // `1.2.0+build-7` is a release with a hyphen in its build metadata.
    text.split('+').next().unwrap_or(text).contains('-')
}

/// Whether `release` is newer than a build of `current`. A pre-release build
/// counts as older than the final release of the same number, so a
/// `1.2.0-beta.1` is still offered `1.2.0`, while `1.2.0` is not offered
/// itself again.
fn is_newer(current: Version, prerelease: bool, release: &Release) -> bool {
    release.version > current || (prerelease && release.version == current)
}

/// Reads the answer of `GET /repos/{owner}/{repo}/releases/latest`.
pub fn parse_release(json: &str) -> Result<Release, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|error| format!("unexpected answer: {error}"))?;
    if value.get("draft").and_then(|v| v.as_bool()) == Some(true)
        || value.get("prerelease").and_then(|v| v.as_bool()) == Some(true)
    {
        return Err("the latest release is not final".to_string());
    }
    let tag = value
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "the release has no version".to_string())?;
    let version = Version::parse(tag).ok_or_else(|| format!("unknown version {tag}"))?;
    let page = value
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|url| url.starts_with("https://github.com/"))
        .unwrap_or(RELEASES_PAGE)
        .to_string();
    let expected = format!("Runes-Setup-{version}.exe");
    let installer = value
        .get("assets")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .find(|asset| asset.get("name").and_then(|v| v.as_str()) == Some(expected.as_str()))
        .and_then(|asset| {
            let url = asset.get("browser_download_url")?.as_str()?;
            if !url.starts_with(DOWNLOAD_PREFIX) {
                return None;
            }
            Some(Installer {
                name: expected.clone(),
                url: url.to_string(),
                size: asset.get("size")?.as_u64()?,
            })
        });
    Ok(Release {
        version,
        page,
        installer,
    })
}

/// Where the check and the download stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release),
    /// The installer is downloaded and verified.
    Ready(Release, PathBuf),
    Failed(String),
}

/// Runs the check and the download in the background. The window polls
/// [`Updater::status`] every frame; the worker asks for a repaint when it is
/// done.
#[derive(Clone)]
pub struct Updater {
    status: Arc<Mutex<Status>>,
    /// Set for the check at launch, which only reports a newer version.
    pub quiet: bool,
    /// The release the quiet check already announced.
    pub announced: Option<Version>,
}

impl Default for Updater {
    fn default() -> Self {
        Self {
            status: Arc::new(Mutex::new(Status::Idle)),
            quiet: false,
            announced: None,
        }
    }
}

impl Updater {
    /// An updater that shows `status` without going online, for screenshots
    /// and tests.
    pub fn showing(status: Status) -> Self {
        Self {
            status: Arc::new(Mutex::new(status)),
            ..Self::default()
        }
    }

    pub fn status(&self) -> Status {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or(Status::Idle)
    }

    fn set(status: &Arc<Mutex<Status>>, value: Status) {
        if let Ok(mut s) = status.lock() {
            *s = value;
        }
    }

    pub fn busy(&self) -> bool {
        matches!(self.status(), Status::Checking | Status::Downloading(_))
    }

    /// Starts a check unless one is running.
    pub fn check(&mut self, ctx: &egui::Context, quiet: bool) {
        // Opening the window while the launch check runs turns that check
        // into this one, so its result is not announced a second time.
        self.quiet = quiet;
        if self.busy() {
            return;
        }
        let status = self.status.clone();
        Self::set(&status, Status::Checking);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = fetch_text(LATEST_API).and_then(|json| parse_release(&json));
            let next = match result {
                Ok(release)
                    if is_newer(
                        Version::current(),
                        Version::current_is_prerelease(),
                        &release,
                    ) =>
                {
                    Status::Available(release)
                }
                Ok(_) => Status::UpToDate,
                Err(error) => Status::Failed(error),
            };
            Self::set(&status, next);
            ctx.request_repaint();
        });
    }

    /// Downloads the installer of `release` into the temporary folder.
    pub fn download(&mut self, ctx: &egui::Context, release: Release) {
        let Some(installer) = release.installer.clone() else {
            return;
        };
        if self.busy() {
            return;
        }
        self.quiet = false;
        let status = self.status.clone();
        Self::set(&status, Status::Downloading(release.clone()));
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let dir = std::env::temp_dir().join("runes-update");
            let path = dir.join(&installer.name);
            let result = std::fs::create_dir_all(&dir)
                .map_err(|error| error.to_string())
                .and_then(|_| download_file(&installer.url, &path))
                .and_then(|_| verify_size(&path, installer.size));
            let next = match result {
                Ok(()) => Status::Ready(release, path),
                Err(error) => {
                    let _ = std::fs::remove_file(&path);
                    Status::Failed(error)
                }
            };
            Self::set(&status, next);
            ctx.request_repaint();
        });
    }
}

fn verify_size(path: &Path, expected: u64) -> Result<(), String> {
    let size = std::fs::metadata(path)
        .map_err(|error| error.to_string())?
        .len();
    if size == expected {
        Ok(())
    } else {
        Err(format!(
            "the download is incomplete ({size} of {expected} bytes)"
        ))
    }
}

/// `curl` with HTTPS only, failing on HTTP errors, quiet but with errors.
fn curl() -> Command {
    let mut command = Command::new("curl");
    command.args([
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--connect-timeout",
        "15",
    ]);
    command
        .arg("--user-agent")
        .arg(concat!("Runes/", env!("CARGO_PKG_VERSION")));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window flashing up behind the editor.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn run(mut command: Command) -> Result<Vec<u8>, String> {
    let output = command.output().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            "curl is not installed".to_string()
        } else {
            error.to_string()
        }
    })?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if message.is_empty() {
            "no connection".to_string()
        } else {
            message
        })
    }
}

fn fetch_text(url: &str) -> Result<String, String> {
    let mut command = curl();
    command
        .args([
            "--max-time",
            "30",
            "--header",
            "Accept: application/vnd.github+json",
        ])
        .arg(url);
    let body = run(command).map_err(|error| {
        if error.contains("error: 404") {
            "no published release was found".to_string()
        } else {
            error
        }
    })?;
    String::from_utf8(body).map_err(|error| error.to_string())
}

fn download_file(url: &str, path: &Path) -> Result<(), String> {
    let mut command = curl();
    command
        .args(["--max-time", "900", "--output"])
        .arg(path)
        .arg(url);
    run(command).map(|_| ())
}

/// Starts the downloaded installer silently. It closes what is left of Runes,
/// updates the installation in place and starts Runes again.
pub fn start_installer(path: &Path) -> Result<(), String> {
    Command::new(path)
        .args([
            "/SILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/CLOSEAPPLICATIONS",
        ])
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Whether this system gets the installer; elsewhere the page opens.
pub fn installs_itself() -> bool {
    cfg!(all(windows, target_arch = "x86_64"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number_not_by_text() {
        assert_eq!(Version::parse("v1.0.0"), Some(Version(1, 0, 0)));
        assert_eq!(Version::parse("1.2"), Some(Version(1, 2, 0)));
        assert!(Version::parse("1.10.0") > Version::parse("1.9.3"));
        assert!(Version::parse("v2.0.0") > Version::parse("1.99.99"));
        assert_eq!(Version::parse("1.1.0-beta"), None);
        assert_eq!(Version::parse("x"), None);
        assert_eq!(Version::parse("1.2.3.4"), None);
        // The build's own version may carry a pre-release suffix; releases are
        // compared with the numeric part.
        let base = env!("CARGO_PKG_VERSION").split(['-', '+']).next().unwrap();
        assert_eq!(Version::current().to_string(), base);
    }

    #[test]
    fn a_prerelease_build_is_offered_the_final_release() {
        let release = |version| Release {
            version,
            page: RELEASES_PAGE.to_string(),
            installer: None,
        };
        // A beta of 1.2.0 still gets the final 1.2.0.
        assert!(is_newer(Version(1, 2, 0), true, &release(Version(1, 2, 0))));
        assert!(!is_newer(
            Version(1, 2, 0),
            false,
            &release(Version(1, 2, 0))
        ));
        assert!(!is_newer(
            Version(1, 2, 0),
            true,
            &release(Version(1, 1, 9))
        ));
        assert!(is_newer(
            Version(1, 2, 0),
            false,
            &release(Version(1, 2, 1))
        ));
    }

    #[test]
    fn pre_releases_are_never_offered() {
        assert!(is_prerelease("1.2.0-beta.1"));
        // Build metadata is not a pre-release and must not trigger the offer
        // of the final release of the same number.
        assert!(!is_prerelease("1.2.0+build.7"));
        assert!(!is_prerelease("1.2.0+build-7"));
        assert!(is_prerelease("1.2.0-rc.1+build-7"));
        assert!(!is_prerelease("1.2.0"));
        assert_eq!(Version::parse("v1.2.0-beta.1"), None);
        let beta = serde_json::json!({
            "tag_name": "v1.2.0-beta.1",
            "draft": false,
            "prerelease": false,
        })
        .to_string();
        assert!(parse_release(&beta).is_err());
    }

    fn release_json(tag: &str, asset: &str, url: &str) -> String {
        serde_json::json!({
            "tag_name": tag,
            "html_url": format!("https://github.com/{REPOSITORY}/releases/tag/{tag}"),
            "draft": false,
            "prerelease": false,
            "assets": [
                {"name": "notes.txt", "browser_download_url": format!("{DOWNLOAD_PREFIX}{tag}/notes.txt"), "size": 3},
                {"name": asset, "browser_download_url": url, "size": 1234}
            ]
        })
        .to_string()
    }

    #[test]
    fn the_installer_of_the_release_is_found() {
        let json = release_json(
            "v1.2.0",
            "Runes-Setup-1.2.0.exe",
            &format!("{DOWNLOAD_PREFIX}v1.2.0/Runes-Setup-1.2.0.exe"),
        );
        let release = parse_release(&json).unwrap();
        assert_eq!(release.version, Version(1, 2, 0));
        assert!(release.page.ends_with("/releases/tag/v1.2.0"));
        let installer = release.installer.unwrap();
        assert_eq!(installer.name, "Runes-Setup-1.2.0.exe");
        assert_eq!(installer.size, 1234);
    }

    #[test]
    fn installers_from_elsewhere_are_ignored() {
        let json = release_json(
            "v1.2.0",
            "Runes-Setup-1.2.0.exe",
            "https://example.com/Runes-Setup-1.2.0.exe",
        );
        assert_eq!(parse_release(&json).unwrap().installer, None);
        // An installer for another version is not this release's.
        let json = release_json(
            "v1.2.0",
            "Runes-Setup-1.1.0.exe",
            &format!("{DOWNLOAD_PREFIX}v1.2.0/Runes-Setup-1.1.0.exe"),
        );
        assert_eq!(parse_release(&json).unwrap().installer, None);
    }

    #[test]
    fn unfinished_or_broken_answers_are_errors() {
        let draft = serde_json::json!({"tag_name": "v9.0.0", "prerelease": true}).to_string();
        assert!(parse_release(&draft).is_err());
        assert!(parse_release("{}").is_err());
        assert!(parse_release("not json").is_err());
    }

    #[test]
    fn a_wrong_size_is_rejected() {
        let path = std::env::temp_dir().join(format!("runes-update-size-{}", std::process::id()));
        std::fs::write(&path, b"abc").unwrap();
        assert!(verify_size(&path, 3).is_ok());
        assert!(verify_size(&path, 4).is_err());
        let _ = std::fs::remove_file(&path);
    }
}
