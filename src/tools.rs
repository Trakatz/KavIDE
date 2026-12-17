//! The Tools tab: which language tools are there, and installing them without admin rights.
//! The download itself is `assets/get-tools.ps1`; this module knows where each tool lands,
//! reads the installer's output for live progress and keeps the user's selection.

use std::collections::{BTreeSet, HashMap};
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

#[derive(Default)]
pub struct ToolsUi {
    pub selected: BTreeSet<&'static str>,
    pub cursor: usize,
    cache: Option<(Instant, Vec<Found>)>,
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
    pub fn toggle(&mut self, id: &'static str) {
        if !self.selected.remove(id) {
            self.selected.insert(id);
        }
    }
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
