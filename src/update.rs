//! KavIDE updates from GitHub releases. Never automatic: KavIDE looks for a new version
//! (at start, or when asked) and a popup asks. "Update now" downloads the release zip
//! and swaps KavIDE.exe / KavIDE-TUI.exe; settings, projects and tools stay untouched.
//! Uses curl.exe and tar.exe that ship with Windows 10/11.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

pub const REPO: &str = "Trakatz/KavIDE";

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub zip_url: String,
    pub size: u64,
    pub page: String,
}

#[derive(Clone, Debug)]
pub enum State {
    Idle,
    Checking { manual: bool },
    Available(Release),
    Downloading(Release),
    /// installed, restart to use it
    Ready(String),
    Failed(String),
}

enum Msg {
    Checked(Result<Option<Release>, String>, bool),
    Installed(Result<String, String>),
}

pub struct Updater {
    pub state: State,
    /// the popup is shown
    pub popup: bool,
    rx: Option<Receiver<Msg>>,
}

impl Default for Updater {
    fn default() -> Self {
        Updater { state: State::Idle, popup: false, rx: None }
    }
}

/// The running version (KAV_FAKE_VERSION pretends to be older, for testing the update).
pub fn current() -> String {
    std::env::var("KAV_FAKE_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string())
}

fn ver(s: &str) -> Vec<u32> {
    s.trim_start_matches('v').split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse().unwrap_or(0)).collect()
}

pub fn newer(a: &str, than: &str) -> bool {
    ver(a) > ver(than)
}

fn curl() -> std::process::Command {
    let sys = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let p = Path::new(&sys).join("System32").join("curl.exe");
    let mut c = std::process::Command::new(if p.is_file() { p } else { PathBuf::from("curl.exe") });
    crate::paths::hide_console(&mut c);
    c
}

fn fetch_latest() -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let out = curl()
        .args(["-s", "-L", "--fail", "-m", "20", "-H", "User-Agent: KavIDE-updater", "-H", "Accept: application/vnd.github+json", &url])
        .output()
        .map_err(|e| format!("curl.exe not found ({e})"))?;
    if !out.status.success() {
        return Err("No connection to GitHub.".into());
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("Unexpected answer from GitHub ({e})"))?;
    let tag = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    let asset = v["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"].as_str().map(|n| n.ends_with("windows-x64.zip")).unwrap_or(false)).cloned());
    let Some(asset) = asset else { return Err(format!("Release v{tag} has no zip.")) };
    Ok(Release {
        version: tag,
        notes: v["body"].as_str().unwrap_or("").replace("\r\n", "\n"),
        zip_url: asset["browser_download_url"].as_str().unwrap_or("").to_string(),
        size: asset["size"].as_u64().unwrap_or(0),
        page: v["html_url"].as_str().unwrap_or("").to_string(),
    })
}

/// Folder of the running exe, and whether it may be replaced.
fn exe_dir() -> Result<(PathBuf, PathBuf), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let stem = exe.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    if stem == "kav-ide" {
        return Err("This is a development build (kav-ide.exe) - build it again instead.".into());
    }
    let dir = exe.parent().ok_or("no folder")?.to_path_buf();
    Ok((exe, dir))
}

fn install(rel: &Release) -> Result<String, String> {
    let (exe, dir) = exe_dir()?;
    let work = crate::paths::data().join("update");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let zip = work.join(format!("KavIDE-v{}.zip", rel.version));
    let st = curl()
        .args(["-s", "-L", "--fail", "-m", "600", "-H", "User-Agent: KavIDE-updater", "-o"])
        .arg(&zip)
        .arg(&rel.zip_url)
        .status()
        .map_err(|e| e.to_string())?;
    if !st.success() || !zip.is_file() {
        return Err("Download failed.".into());
    }
    let ext = work.join("x");
    std::fs::create_dir_all(&ext).map_err(|e| e.to_string())?;
    let sys = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let mut tar = std::process::Command::new(Path::new(&sys).join("System32").join("tar.exe"));
    tar.arg("-xf").arg(&zip).arg("-C").arg(&ext);
    crate::paths::hide_console(&mut tar);
    if !tar.status().map(|s| s.success()).unwrap_or(false) {
        return Err("Could not unpack the zip.".into());
    }
    // the zip holds one folder KavIDE-vX.Y.Z-windows-x64/
    let root = std::fs::read_dir(&ext).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| p.join("KavIDE.exe").is_file()).ok_or("KavIDE.exe is missing in the zip.")?;
    // a running exe can't be overwritten, but renamed: old -> *.old, new in its place
    let swap = |src: &Path, dst: &Path| -> Result<(), String> {
        if dst.exists() {
            let old = dst.with_extension("exe.old");
            let _ = std::fs::remove_file(&old);
            std::fs::rename(dst, &old).map_err(|e| format!("{}: {e}", dst.display()))?;
        }
        std::fs::copy(src, dst).map(|_| ()).map_err(|e| format!("{}: {e}", dst.display()))
    };
    swap(&root.join("KavIDE.exe"), &dir.join("KavIDE.exe"))?;
    if root.join("KavIDE-TUI.exe").is_file() {
        swap(&root.join("KavIDE-TUI.exe"), &dir.join("KavIDE-TUI.exe"))?;
    }
    // renamed copies (e.g. MyIDE.exe) get the matching new program too
    let name = exe.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if !name.eq_ignore_ascii_case("KavIDE.exe") && !name.eq_ignore_ascii_case("KavIDE-TUI.exe") {
        let src = if crate::paths::tui_exe() && root.join("KavIDE-TUI.exe").is_file() { root.join("KavIDE-TUI.exe") } else { root.join("KavIDE.exe") };
        swap(&src, &exe)?;
    }
    // the helper files, where they already are
    for f in ["get-tools.ps1", "Install Tools.cmd", "README.md", "INSTALL.txt"] {
        let dst = dir.join(f);
        if dst.is_file() && root.join(f).is_file() {
            let _ = std::fs::copy(root.join(f), &dst);
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    Ok(rel.version.clone())
}

/// After an update: remove the old programs and the download folder.
pub fn cleanup() {
    if let Ok((_, dir)) = exe_dir() {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().to_lowercase().ends_with(".exe.old") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }
    let w = crate::paths::home().join("data").join("update");
    if w.is_dir() {
        let _ = std::fs::remove_dir_all(w);
    }
}

impl Updater {
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }

    /// Look for a new version. `manual`: also say when there is none.
    pub fn check(&mut self, ctx: &egui::Context, manual: bool) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = fetch_latest().map(|rel| if newer(&rel.version, &current()) { Some(rel) } else { None });
            let _ = tx.send(Msg::Checked(r, manual));
            ctx.request_repaint();
        });
        self.rx = Some(rx);
        self.state = State::Checking { manual };
    }

    pub fn start_install(&mut self, ctx: &egui::Context) {
        let State::Available(rel) = self.state.clone() else { return };
        if let Err(e) = exe_dir() {
            self.state = State::Failed(e);
            return;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let r2 = rel.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Installed(install(&r2)));
            ctx.request_repaint();
        });
        self.rx = Some(rx);
        self.state = State::Downloading(rel);
    }

    /// Results of the background work; `skip` = version the user does not want.
    /// Returns a message for a toast (text, is_error).
    pub fn poll(&mut self, skip: &str) -> Option<(String, bool)> {
        let msg = self.rx.as_ref()?.try_recv().ok()?;
        self.rx = None;
        match msg {
            Msg::Checked(Ok(Some(rel)), manual) => {
                if manual || rel.version != skip.trim_start_matches('v') {
                    self.popup = true;
                }
                self.state = State::Available(rel);
                None
            }
            Msg::Checked(Ok(None), manual) => {
                self.state = State::Idle;
                manual.then(|| (format!("KavIDE v{} is the newest version.", current()), false))
            }
            Msg::Checked(Err(e), manual) => {
                self.state = State::Idle;
                manual.then(|| (format!("Could not look for updates: {e}"), true))
            }
            Msg::Installed(Ok(v)) => {
                self.state = State::Ready(v);
                self.popup = true;
                None
            }
            Msg::Installed(Err(e)) => {
                self.state = State::Failed(e);
                self.popup = true;
                None
            }
        }
    }
}

/// Start the (new) program again and let this one close.
pub fn restart() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::Command::new(&exe).args(args).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Release notes as plain lines (Markdown marks removed).
pub fn note_lines(notes: &str) -> Vec<(String, bool)> {
    notes
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let t = l.trim();
            if let Some(h) = t.strip_prefix("## ").or_else(|| t.strip_prefix("# ")) {
                (h.to_string(), true)
            } else {
                let t = t.strip_prefix("* ").or_else(|| t.strip_prefix("- ")).map(|x| format!("•  {x}")).unwrap_or_else(|| t.to_string());
                (t.replace("**", "").replace('`', ""), false)
            }
        })
        .collect()
}

pub fn size_text(b: u64) -> String {
    format!("{:.1} MB", b as f64 / 1_048_576.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compares_versions() {
        assert!(newer("0.6.10", "0.6.9"));
        assert!(newer("v1.0.0", "0.9.9"));
        assert!(!newer("0.6.1", "0.6.1"));
        assert!(!newer("0.6.0", "0.6.1"));
    }
}
