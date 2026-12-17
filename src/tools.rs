//! The Tools tab: which language tools are there, and installing them without admin rights.
//! The download itself is `assets/get-tools.ps1`; this module knows where each tool lands,
//! reads the installer's output for live progress and keeps the user's selection.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct ToolDef {
    /// name the installer script knows
    pub id: &'static str,
    pub name: &'static str,
    pub what: &'static str,
    /// main program, relative to `tools/` (the JDK: relative to the KavIDE folder)
    pub exe: &'static str,
    /// program to look for on the system PATH
    pub sys: &'static str,
    /// about this much disk space once installed
    pub mb: u32,
}

pub const TOOLS: &[ToolDef] = &[
    ToolDef { id: "jdk", name: "Java (JDK)", what: "Compile and run Java, code completion", exe: "jdk/bin/javac.exe", sys: "javac", mb: 290 },
    ToolDef { id: "busybox", name: "BusyBox", what: "Linux commands in the kavsh terminal (ls, grep, cat ...)", exe: "busybox/busybox.exe", sys: "busybox", mb: 2 },
    ToolDef { id: "python", name: "Python", what: "Python 3 with pip", exe: "python/python.exe", sys: "python", mb: 50 },
    ToolDef { id: "node", name: "Node.js", what: "JavaScript and TypeScript (tsc)", exe: "node/node.exe", sys: "node", mb: 145 },
    ToolDef { id: "mingw", name: "C / C++", what: "MinGW GCC compiler (gcc, g++)", exe: "mingw/bin/gcc.exe", sys: "gcc", mb: 950 },
    ToolDef { id: "kotlin", name: "Kotlin", what: "Kotlin compiler (needs the JDK)", exe: "kotlin/bin/kotlinc.bat", sys: "kotlinc", mb: 95 },
    ToolDef { id: "go", name: "Go", what: "Go compiler and tools", exe: "go/bin/go.exe", sys: "go", mb: 270 },
    ToolDef { id: "rust", name: "Rust", what: "rustc and cargo (GNU toolchain)", exe: "rust/cargo/bin/rustc.exe", sys: "rustc", mb: 880 },
    ToolDef { id: "dotnet", name: "C# (.NET SDK)", what: "dotnet build / run", exe: "dotnet/dotnet.exe", sys: "dotnet", mb: 790 },
    ToolDef { id: "ruby", name: "Ruby", what: "Ruby interpreter", exe: "ruby/bin/ruby.exe", sys: "ruby", mb: 295 },
    ToolDef { id: "php", name: "PHP", what: "PHP interpreter", exe: "php/php.exe", sys: "php", mb: 110 },
    ToolDef { id: "dart", name: "Dart", what: "Dart SDK", exe: "dart/bin/dart.exe", sys: "dart", mb: 620 },
    ToolDef { id: "lua", name: "Lua", what: "Lua interpreter", exe: "lua/lua.exe", sys: "lua", mb: 2 },
];

#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    /// in KavIDE's own jdk/ or tools/ folder
    Portable(PathBuf),
    /// installed in Windows, found on PATH
    System(PathBuf),
    Missing,
}

/// What the running installer says about a tool.
#[derive(Clone, Debug, PartialEq)]
pub enum Live {
    Installing,
    Done(String),
    Failed(String),
    Already,
}

/// Installed and newest version of a tool (texts as the installer prints them).
#[derive(Clone, Debug, Default)]
pub struct VerInfo {
    pub installed: String,
    pub latest: String,
}

impl VerInfo {
    /// The installed version, short: `25.0.1`.
    pub fn have(&self) -> Option<String> {
        ver_key(&self.installed).map(|v| join(&v))
    }
    /// The newer version, if there is one.
    pub fn update(&self) -> Option<String> {
        let (a, b) = (ver_key(&self.installed)?, ver_key(&self.latest)?);
        (b > a).then(|| join(&b))
    }
}

fn join(v: &[u32]) -> String {
    v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(".")
}

/// First version number in a text: `rustc 1.100.1 (abc)` -> [1, 100, 1].
pub fn ver_key(s: &str) -> Option<Vec<u32>> {
    let re = regex::Regex::new(r"\d+(?:\.\d+)+").ok()?;
    let m = re.find(s)?;
    Some(m.as_str().split('.').filter_map(|p| p.parse().ok()).collect())
}

#[derive(Default)]
pub struct ToolsUi {
    pub selected: BTreeSet<&'static str>,
    pub cursor: usize,
    cache: Option<(Instant, Vec<Found>)>,
    /// result of the last update check
    pub versions: HashMap<String, VerInfo>,
    pub checked: bool,
    check_rx: Option<Receiver<Result<HashMap<String, VerInfo>, String>>>,
    pub check_error: Option<String>,
    /// tools being removed right now
    pub removing: HashSet<String>,
    remove_rx: Vec<Receiver<(String, Result<(), String>)>>,
    /// the tool whose "Uninstall?" question is open
    pub confirm_remove: Option<&'static str>,
}

impl ToolsUi {
    /// Status of every tool in [`TOOLS`] order; looked up at most every 2 seconds.
    pub fn status(&mut self, java_home: &str) -> Vec<Found> {
        if let Some((t, v)) = &self.cache {
            if t.elapsed() < Duration::from_secs(2) {
                return v.clone();
            }
        }
        let v: Vec<Found> = TOOLS.iter().map(|t| find(t, java_home)).collect();
        self.cache = Some((Instant::now(), v.clone()));
        v
    }
    pub fn refresh(&mut self) {
        self.cache = None;
    }
    pub fn checking(&self) -> bool {
        self.check_rx.is_some()
    }

    /// Ask the installer which versions are installed and which are the newest (in the background).
    pub fn start_check(&mut self, ctx: &egui::Context) {
        if self.check_rx.is_some() {
            return;
        }
        let script = match write_script() {
            Ok(p) => p,
            Err(e) => {
                self.check_error = Some(e);
                return;
            }
        };
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut cmd = std::process::Command::new("powershell.exe");
            cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(&script).arg("-Root").arg(crate::paths::home()).arg("-Check");
            crate::paths::hide_console(&mut cmd);
            let res = match cmd.output() {
                Ok(o) => {
                    let text = String::from_utf8_lossy(&o.stdout);
                    let mut m = HashMap::new();
                    for line in text.lines() {
                        let f: Vec<&str> = line.split('\t').collect();
                        if f.len() >= 4 && f[0] == "CHECK" {
                            m.insert(f[1].to_string(), VerInfo { installed: f[2].trim().to_string(), latest: f[3].trim().to_string() });
                        }
                    }
                    Ok(m)
                }
                Err(e) => Err(format!("Could not start PowerShell: {e}")),
            };
            let _ = tx.send(res);
            ctx.request_repaint();
        });
        self.check_rx = Some(rx);
        self.check_error = None;
    }

    /// Remove a tool's folder (in the background).
    pub fn start_remove(&mut self, id: &'static str, dir: PathBuf, ctx: &egui::Context) {
        if !self.removing.insert(id.to_string()) {
            return;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = std::fs::remove_dir_all(&dir).map_err(|e| e.to_string());
            let _ = tx.send((id.to_string(), r));
            ctx.request_repaint();
        });
        self.remove_rx.push(rx);
    }

    /// Collect finished checks / removals. Returns messages for the user (text, is_error).
    pub fn poll(&mut self) -> Vec<(String, bool)> {
        let mut msgs = Vec::new();
        if let Some(rx) = &self.check_rx {
            if let Ok(r) = rx.try_recv() {
                self.check_rx = None;
                self.checked = true;
                match r {
                    Ok(m) => self.versions = m,
                    Err(e) => self.check_error = Some(e),
                }
            }
        }
        let mut keep = Vec::new();
        for rx in self.remove_rx.drain(..) {
            match rx.try_recv() {
                Ok((id, r)) => {
                    self.removing.remove(&id);
                    self.versions.remove(&id);
                    self.cache = None;
                    let name = def(&id).map(|t| t.name).unwrap_or("Tool");
                    msgs.push(match r {
                        Ok(_) => (format!("{name} uninstalled."), false),
                        Err(e) => (format!("{name}: could not remove everything ({e}). Is a program of it still running?"), true),
                    });
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => keep.push(rx),
                Err(_) => {}
            }
        }
        self.remove_rx = keep;
        msgs
    }

    /// Ids of portable tools with a newer version.
    pub fn updates(&self) -> Vec<&'static str> {
        TOOLS.iter().filter(|t| self.versions.get(t.id).and_then(|v| v.update()).is_some()).map(|t| t.id).collect()
    }

    pub fn toggle(&mut self, id: &'static str) {
        if !self.selected.remove(id) {
            self.selected.insert(id);
        }
    }
}

/// The installer script, written next to the settings (it is built into KavIDE.exe).
pub fn write_script() -> Result<PathBuf, String> {
    let script = crate::paths::data().join("get-tools.ps1");
    std::fs::write(&script, include_str!("../assets/get-tools.ps1")).map_err(|e| format!("Could not write {}: {e}", script.display()))?;
    Ok(script)
}

pub fn def(id: &str) -> Option<&'static ToolDef> {
    TOOLS.iter().find(|t| t.id == id)
}

pub fn find(t: &ToolDef, java_home: &str) -> Found {
    if t.id == "jdk" {
        let own = crate::paths::home().join(t.exe);
        if own.is_file() {
            return Found::Portable(crate::paths::home().join("jdk"));
        }
        if let Some(h) = crate::paths::jdk_home(java_home) {
            if h.join("bin").join("javac.exe").is_file() {
                return Found::System(h);
            }
        }
    } else {
        let dirs = [crate::paths::tools_dir(), Some(crate::paths::home().join("tools"))];
        for d in dirs.into_iter().flatten() {
            let p = d.join(t.exe);
            if p.is_file() {
                let top = t.exe.split('/').next().unwrap_or(t.id);
                return Found::Portable(d.join(top));
            }
        }
    }
    match on_path(t.sys) {
        Some(p) => Found::System(p),
        None => Found::Missing,
    }
}

/// A program on PATH that is not one of KavIDE's own (those count as portable).
fn on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let home = crate::paths::home().to_path_buf();
    for dir in std::env::split_paths(&path) {
        if dir.starts_with(&home) || dir.to_string_lossy().contains("WindowsApps") {
            // KavIDE's folders, and the Microsoft Store "python.exe" that only opens the Store
            continue;
        }
        for ext in ["exe", "cmd", "bat"] {
            let p = dir.join(format!("{name}.{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Progress per tool, read from what get-tools.ps1 prints:
/// `jdk      installing ...`, `jdk      OK   25.0.1`, `jdk      FAIL reason`, `jdk      already there`.
pub fn parse_log(text: &str, into: &mut HashMap<String, Live>) {
    for line in text.lines() {
        let line = line.trim_end();
        let mut it = line.splitn(2, char::is_whitespace);
        let id = it.next().unwrap_or("");
        if def(id).is_none() {
            continue;
        }
        let rest = it.next().unwrap_or("").trim_start();
        let live = if rest.starts_with("installing") {
            Live::Installing
        } else if let Some(v) = rest.strip_prefix("OK") {
            Live::Done(v.trim().to_string())
        } else if let Some(v) = rest.strip_prefix("FAIL") {
            Live::Failed(v.trim().to_string())
        } else if rest.starts_with("already there") {
            Live::Already
        } else {
            continue;
        };
        into.insert(id.to_string(), live);
    }
}

pub fn size_text(mb: u32) -> String {
    if mb >= 1000 {
        format!("{:.1} GB", mb as f32 / 1000.0)
    } else {
        format!("{mb} MB")
    }
}

/// Short path for display: inside the KavIDE folder relative to it.
pub fn short(p: &Path) -> String {
    match p.strip_prefix(crate::paths::home()) {
        Ok(r) => r.display().to_string().replace('\\', "/"),
        Err(_) => p.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        let v = VerInfo { installed: "rustc 1.99.0 (abc 2026-01-01)".into(), latest: "rustc 1.100.1".into() };
        assert_eq!(v.update().as_deref(), Some("1.100.1"));
        let v = VerInfo { installed: "25.0.5.1".into(), latest: "Temurin jdk-25.0.5.1+2".into() };
        assert_eq!(v.update(), None);
        assert_eq!(ver_key("winlibs-x86_64-posix-seh-gcc-16.2.0-mingw"), Some(vec![16, 2, 0]));
    }

    #[test]
    fn reads_installer_output() {
        let mut m = HashMap::new();
        parse_log("KavIDE tools -> C:\\x\njdk      installing ...\n  downloading https://...\npython   already there\n", &mut m);
        assert_eq!(m.get("jdk"), Some(&Live::Installing));
        parse_log("jdk      OK   25.0.1+8\nnode     FAIL download failed\n", &mut m);
        assert_eq!(m.get("jdk"), Some(&Live::Done("25.0.1+8".into())));
        assert_eq!(m.get("node"), Some(&Live::Failed("download failed".into())));
        assert_eq!(m.get("python"), Some(&Live::Already));
        assert!(m.get("KavIDE").is_none());
    }
}
