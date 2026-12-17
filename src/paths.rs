//! All paths are relative to the portable installation folder (the folder containing KavIDE.exe).
//! Nothing is written outside of it.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static HOME: OnceLock<PathBuf> = OnceLock::new();

/// The portable installation folder.
pub fn home() -> &'static Path {
    HOME.get_or_init(|| {
        if let Ok(h) = std::env::var("KAV_HOME") {
            return PathBuf::from(h);
        }
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
        let mut dir = exe.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
        // Running from `cargo run` / target\release: use the project root.
        let name = dir.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if (name == "release" || name == "debug")
            && dir.parent().and_then(|p| p.file_name()).map(|n| n == "target").unwrap_or(false)
        {
            dir = dir.parent().unwrap().parent().unwrap().to_path_buf();
        }
        dir
    })
}

/// The folder with the portable toolchains (`tools/` next to KavIDE.exe).
/// A copy in versions\vX.Y.Z finds the one two folders up.
/// Started as the terminal-mode program: `KavIDE-TUI.exe` (any exe name with "tui") or `--tui`.
pub fn tui_exe() -> bool {
    if std::env::args().skip(1).any(|a| a == "--tui") {
        return true;
    }
    if std::env::args().skip(1).any(|a| a == "--gui") {
        return false;
    }
    std::env::current_exe()
        .ok()
        .and_then(|e| e.file_stem().map(|s| s.to_string_lossy().to_lowercase()))
        .map(|s| s.contains("tui"))
        .unwrap_or(false)
}

pub fn tools_dir() -> Option<PathBuf> {
    if let Some(t) = std::env::var_os("KAV_TOOLS").map(PathBuf::from).filter(|t| t.is_dir()) {
        return Some(t);
    }
    home().ancestors().take(3).map(|d| d.join("tools")).find(|t| t.is_dir())
}

/// Folders of `tools/` that hold programs, in PATH order.
pub fn tool_bin_dirs(tools: &Path) -> Vec<PathBuf> {
    const BINS: &[&str] = &[
        "mingw/bin",
        "python",
        "python/Scripts",
        "node",
        "rust/cargo/bin",
        "go/bin",
        "dotnet",
        "kotlin/bin",
        "lua",
        "ruby/bin",
        "php",
        "dart/bin",
        "busybox",
    ];
    BINS.iter().map(|b| tools.join(b)).filter(|d| d.is_dir()).collect()
}

/// Make KavIDE portable: the bundled JDK and toolchains go in front of PATH of this
/// process, so build/run commands, the "needs X" checks and every terminal find them
/// on any PC (USB stick), without installing anything.
pub fn setup_portable_env(java_home: &str, enabled: bool) {
    if !enabled {
        return;
    }
    let mut front: Vec<PathBuf> = Vec::new();
    if let Some(jh) = jdk_home(java_home) {
        std::env::set_var("JAVA_HOME", &jh);
        front.push(jh.join("bin"));
    }
    if let Some(t) = tools_dir() {
        front.extend(tool_bin_dirs(&t));
        let rust = t.join("rust");
        if rust.join("rustup").is_dir() {
            std::env::set_var("RUSTUP_HOME", rust.join("rustup"));
            std::env::set_var("CARGO_HOME", rust.join("cargo"));
        }
        if t.join("dotnet").is_dir() {
            std::env::set_var("DOTNET_ROOT", t.join("dotnet"));
            std::env::set_var("DOTNET_CLI_TELEMETRY_OPTOUT", "1");
            std::env::set_var("DOTNET_NOLOGO", "1");
            std::env::set_var("DOTNET_MULTILEVEL_LOOKUP", "0");
        }
        if t.join("python").is_dir() {
            std::env::set_var("PYTHONUTF8", "1");
        }
        if t.join("php").join("php.ini").is_file() {
            std::env::set_var("PHPRC", t.join("php"));
        }
    }
    if front.is_empty() {
        return;
    }
    let old: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let rest = old.into_iter().filter(|p| !front.contains(p));
    if let Ok(p) = std::env::join_paths(front.iter().cloned().chain(rest)) {
        std::env::set_var("PATH", p);
    }
}

/// data/bin: small commands for KavIDE's terminals (`neofetch` in PowerShell and cmd),
/// put in front of PATH of this process so every terminal finds them.
pub fn setup_command_dir() {
    let dir = data().join("bin");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let cmd = format!("@echo off\r\n\"{}\" --neofetch %*\r\n", exe.display());
        let f = dir.join("neofetch.cmd");
        if std::fs::read_to_string(&f).ok().as_deref() != Some(cmd.as_str()) {
            let _ = std::fs::write(&f, cmd);
        }
    }
    let old: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if old.first() == Some(&dir) {
        return;
    }
    let rest = old.into_iter().filter(|p| p != &dir);
    if let Ok(p) = std::env::join_paths(std::iter::once(dir.clone()).chain(rest)) {
        std::env::set_var("PATH", p);
    }
}

/// For saved state: paths inside the KavIDE folder are stored relative to it, so the
/// session still works when the folder moves (USB stick with another drive letter).
pub fn to_portable(p: &Path) -> String {
    match p.strip_prefix(home()) {
        Ok(r) if !r.as_os_str().is_empty() => r.display().to_string(),
        _ => p.display().to_string(),
    }
}

/// Inverse of [`to_portable`]: relative paths are inside the KavIDE folder.
pub fn from_portable(s: &str) -> PathBuf {
    let p = PathBuf::from(s);
    if p.is_relative() {
        home().join(p)
    } else {
        p
    }
}

pub fn data() -> PathBuf {
    let p = home().join("data");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn themes() -> PathBuf {
    let p = home().join("themes");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn settings_file() -> PathBuf { data().join("settings.json") }
pub fn keybindings_file() -> PathBuf { data().join("keybindings.json") }
pub fn state_file() -> PathBuf { data().join("state.json") }

/// JDK used for compiling/running: setting `java.home`, else bundled `jdk/`, else JAVA_HOME.
pub fn jdk_home(configured: &str) -> Option<PathBuf> {
    if !configured.trim().is_empty() {
        let mut p = PathBuf::from(configured.trim());
        if p.is_relative() {
            p = home().join(p);
        }
        if p.join("bin").is_dir() {
            return Some(p);
        }
    }
    let bundled = home().join("jdk");
    if bundled.join("bin").is_dir() {
        return Some(bundled);
    }
    std::env::var("JAVA_HOME").ok().map(PathBuf::from).filter(|p| p.join("bin").is_dir())
}

pub fn jdk_tool(configured: &str, tool: &str) -> PathBuf {
    let exe = if cfg!(windows) { format!("{tool}.exe") } else { tool.to_string() };
    match jdk_home(configured) {
        Some(h) => h.join("bin").join(exe),
        None => PathBuf::from(exe),
    }
}

/// Spawn helper processes without flashing a console window on Windows.
pub fn hide_console(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Path relative to `base` for display, with forward slashes.
/// Mouse position inside the window (in points), read from the OS.
/// While files are dragged in from Windows Explorer, the window gets no mouse moves,
/// so egui's own pointer position is stale then.
pub fn os_cursor(ctx: &egui::Context) -> Option<egui::Pos2> {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct Point {
            x: i32,
            y: i32,
        }
        #[link(name = "user32")]
        extern "system" {
            fn GetCursorPos(p: *mut Point) -> i32;
        }
        let mut p = Point { x: 0, y: 0 };
        // SAFETY: GetCursorPos only writes the POINT we pass
        if unsafe { GetCursorPos(&mut p) } == 0 {
            return None;
        }
        let (inner, ppp) = ctx.input(|i| (i.viewport().inner_rect, i.pixels_per_point()));
        let inner = inner?;
        Some(egui::pos2(p.x as f32 / ppp - inner.min.x, p.y as f32 / ppp - inner.min.y))
    }
    #[cfg(not(windows))]
    {
        ctx.input(|i| i.pointer.latest_pos())
    }
}

pub fn relative(path: &Path, base: Option<&Path>) -> String {
    if let Some(b) = base {
        if let Ok(r) = path.strip_prefix(b) {
            return r.to_string_lossy().replace('\\', "/");
        }
    }
    path.to_string_lossy().to_string()
}
