//! `neofetch` for KavIDE's terminals: `KavIDE.exe --neofetch` prints a coffee cup and
//! facts about this PC, KavIDE and its tools. kavsh calls it as a function; PowerShell and
//! cmd find `neofetch.cmd` in data/bin (on PATH inside KavIDE).

use std::path::PathBuf;

const RESET: &str = "\x1b[0m";

/// The cup: the first 3 lines are steam.
const LOGO: [&str; 11] = [
    "     ) )  (  (",
    "    ( (    ) )",
    "     ) )  (  (",
    "   ____________",
    "  |~~~~~~~~~~~~|__",
    "  |            |  \\",
    "  |   K A V    |  |",
    "  |            |__/",
    "  |            |",
    "   \\__________/",
    "  ==============",
];

pub fn run(args: &[String]) {
    let plain = args.iter().any(|a| a == "--no-color");
    let (steam, cup, coffee, accent, label) = if plain {
        ("", "", "", "", "")
    } else {
        ("\x1b[38;5;250m", "\x1b[1;38;5;75m", "\x1b[38;5;137m", "\x1b[1;38;5;75m", "\x1b[1;38;5;117m")
    };
    let rs = if plain { "" } else { RESET };

    let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".into());
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "pc".into());
    let title = format!("{accent}{user}{rs}@{accent}{host}{rs}");
    let mut info: Vec<(String, String)> = Vec::new();
    let (os, build) = windows_version();
    info.push(("OS".into(), os));
    if !build.is_empty() {
        info.push(("Kernel".into(), build));
    }
    info.push(("Uptime".into(), uptime()));
    let shell = std::env::var("KAV_SHELL").ok().filter(|s| !s.is_empty()).or_else(|| args.iter().position(|a| a == "--shell").and_then(|i| args.get(i + 1).cloned()));
    if let Some(s) = shell {
        info.push(("Shell".into(), s));
    }
    let mode = std::env::var("KAV_MODE").unwrap_or_default();
    let term = if mode == "tui" { "KavIDE TUI" } else if mode == "gui" { "KavIDE" } else { "" };
    if !term.is_empty() {
        info.push(("Terminal".into(), term.into()));
    }
    info.push(("IDE".into(), format!("KavIDE v{}", env!("CARGO_PKG_VERSION"))));
    if let Some(t) = theme() {
        info.push(("Theme".into(), t));
    }
    info.push(("Java".into(), java_version().unwrap_or_else(|| "not installed (Tools tab)".into())));
    let status: Vec<_> = crate::tools::TOOLS.iter().map(|t| crate::tools::find(t, "")).collect();
    let have: Vec<&str> = crate::tools::TOOLS.iter().zip(&status).filter(|(_, f)| **f != crate::tools::Found::Missing).map(|(t, _)| t.id).collect();
    info.push(("Tools".into(), format!("{}/{}  {}", have.len(), crate::tools::TOOLS.len(), have.join(" "))));
    if let Some(c) = cpu() {
        info.push(("CPU".into(), c));
    }
    for g in gpus() {
        info.push(("GPU".into(), g));
    }
    if let Some(m) = memory() {
        info.push(("Memory".into(), m));
    }
    if let Some(d) = disk() {
        info.push(("Disk".into(), d));
    }

    let mut right: Vec<String> = vec![title, "-".repeat(user.len() + host.len() + 1)];
    for (k, v) in &info {
        right.push(format!("{label}{k}{rs}: {v}"));
    }
    right.push(String::new());
    if !plain {
        let row = |base: u8| (0..8).map(|i| format!("\x1b[48;5;{}m   ", base + i)).collect::<String>() + RESET;
        right.push(row(0));
        right.push(row(8));
    }
    let n = right.len().max(LOGO.len());
    let mut out = String::from("\n");
    for i in 0..n {
        let l = LOGO.get(i).copied().unwrap_or("");
        let col = if i < 3 { steam } else { cup };
        let pad = " ".repeat(19usize.saturating_sub(l.chars().count()));
        let body = l.replace("~~~~~~~~~~~~", &format!("{coffee}~~~~~~~~~~~~{cup}")).replace("K A V", &format!("{accent}K A V{cup}"));
        out.push_str(&format!("  {col}{body}{rs}{pad}  {}\n", right.get(i).map(String::as_str).unwrap_or("")));
    }
    write_out(&out);
}

fn uptime() -> String {
    let ms = tick_ms();
    let m = ms / 60_000;
    let (d, h, m) = (m / 1440, (m / 60) % 24, m % 60);
    let mut v = Vec::new();
    if d > 0 {
        v.push(format!("{d} day{}", if d == 1 { "" } else { "s" }));
    }
    if h > 0 {
        v.push(format!("{h} hour{}", if h == 1 { "" } else { "s" }));
    }
    v.push(format!("{m} min"));
    v.join(", ")
}

fn theme() -> Option<String> {
    let s = std::fs::read_to_string(crate::paths::home().join("data").join("settings.json")).ok()?;
    let re = regex::Regex::new(r#""workbench\.colorTheme"\s*:\s*"([^"]+)""#).ok()?;
    re.captures(&s).map(|c| c[1].to_string()).or_else(|| Some("Midnight Blue".into()))
}

fn java_version() -> Option<String> {
    let home: PathBuf = crate::paths::jdk_home("")?;
    let rel = std::fs::read_to_string(home.join("release")).ok()?;
    let get = |k: &str| rel.lines().find_map(|l| l.strip_prefix(&format!("{k}=")).map(|v| v.trim_matches('"').to_string()));
    let v = get("JAVA_VERSION")?;
    let vendor = get("IMPLEMENTOR").map(|i| i.replace("Eclipse Adoptium", "Temurin")).unwrap_or_default();
    Some(format!("{v} {vendor}").trim().to_string())
}

fn gib(b: u64) -> String {
    format!("{:.1} GiB", b as f64 / 1024f64.powi(3))
}

// ------------------------------------------------------------------ Windows calls

#[cfg(windows)]
mod win {
    #[repr(C)]
    pub struct MemStatus {
        pub len: u32,
        pub load: u32,
        pub total_phys: u64,
        pub avail_phys: u64,
        pub total_page: u64,
        pub avail_page: u64,
        pub total_virt: u64,
        pub avail_virt: u64,
        pub avail_ext: u64,
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetTickCount64() -> u64;
        pub fn GlobalMemoryStatusEx(m: *mut MemStatus) -> i32;
        pub fn GetDiskFreeSpaceExW(dir: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
        pub fn GetStdHandle(n: u32) -> isize;
        pub fn GetFileType(h: isize) -> u32;
        pub fn AttachConsole(pid: u32) -> i32;
        pub fn CreateFileW(name: *const u16, access: u32, share: u32, sec: *const u8, disp: u32, flags: u32, tmpl: isize) -> isize;
        pub fn WriteConsoleW(h: isize, buf: *const u16, n: u32, written: *mut u32, res: *const u8) -> i32;
        pub fn GetConsoleMode(h: isize, mode: *mut u32) -> i32;
        pub fn SetConsoleMode(h: isize, mode: u32) -> i32;
    }
    #[link(name = "advapi32")]
    extern "system" {
        pub fn RegGetValueW(key: isize, sub: *const u16, val: *const u16, flags: u32, ty: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    }
    pub const HKLM: isize = 0x8000_0002u32 as i32 as isize;

    pub fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn reg_str(sub: &str, val: &str) -> Option<String> {
        let (s, v) = (w(sub), w(val));
        let mut buf = vec![0u16; 512];
        let mut len = (buf.len() * 2) as u32;
        // RRF_RT_REG_SZ
        let r = unsafe { RegGetValueW(HKLM, s.as_ptr(), v.as_ptr(), 0x2, std::ptr::null_mut(), buf.as_mut_ptr() as *mut u8, &mut len) };
        if r != 0 {
            return None;
        }
        let n = (len as usize / 2).saturating_sub(1);
        Some(String::from_utf16_lossy(&buf[..n]).trim().to_string()).filter(|s| !s.is_empty())
    }

    pub fn reg_dword(sub: &str, val: &str) -> Option<u32> {
        let (s, v) = (w(sub), w(val));
        let mut d: u32 = 0;
        let mut len = 4u32;
        // RRF_RT_REG_DWORD
        let r = unsafe { RegGetValueW(HKLM, s.as_ptr(), v.as_ptr(), 0x10, std::ptr::null_mut(), &mut d as *mut u32 as *mut u8, &mut len) };
        (r == 0).then_some(d)
    }
}

#[cfg(windows)]
fn tick_ms() -> u64 {
    unsafe { win::GetTickCount64() }
}
#[cfg(not(windows))]
fn tick_ms() -> u64 {
    0
}

#[cfg(windows)]
fn windows_version() -> (String, String) {
    const CV: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build: u32 = win::reg_str(CV, "CurrentBuildNumber").and_then(|b| b.parse().ok()).unwrap_or(0);
    let ubr = win::reg_dword(CV, "UBR").unwrap_or(0);
    let mut name = win::reg_str(CV, "ProductName").unwrap_or_else(|| "Windows".into());
    if build >= 22000 {
        // Windows 11 still calls itself "Windows 10" in the registry
        name = name.replace("Windows 10", "Windows 11");
    }
    if let Some(dv) = win::reg_str(CV, "DisplayVersion") {
        name = format!("{name} {dv}");
    }
    (format!("{name} x86_64"), if build > 0 { format!("10.0.{build}.{ubr}") } else { String::new() })
}
#[cfg(not(windows))]
fn windows_version() -> (String, String) {
    (std::env::consts::OS.into(), String::new())
}

#[cfg(windows)]
fn cpu() -> Option<String> {
    let name = win::reg_str(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString")?;
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0);
    Some(if n > 0 { format!("{name} ({n})") } else { name })
}
#[cfg(not(windows))]
fn cpu() -> Option<String> {
    None
}

#[cfg(windows)]
fn gpus() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for i in 0..6 {
        let key = format!(r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{i:04}");
        if let Some(d) = win::reg_str(&key, "DriverDesc") {
            if !d.contains("Basic Display") && !d.contains("Basic Render") && !v.contains(&d) {
                v.push(d);
            }
        }
    }
    v
}
#[cfg(not(windows))]
fn gpus() -> Vec<String> {
    Vec::new()
}

#[cfg(windows)]
fn memory() -> Option<String> {
    let mut m = win::MemStatus { len: std::mem::size_of::<win::MemStatus>() as u32, load: 0, total_phys: 0, avail_phys: 0, total_page: 0, avail_page: 0, total_virt: 0, avail_virt: 0, avail_ext: 0 };
    if unsafe { win::GlobalMemoryStatusEx(&mut m) } == 0 {
        return None;
    }
    let used = m.total_phys - m.avail_phys;
    Some(format!("{} / {} ({}%)", gib(used), gib(m.total_phys), m.load))
}
#[cfg(not(windows))]
fn memory() -> Option<String> {
    None
}

#[cfg(windows)]
fn disk() -> Option<String> {
    let home = crate::paths::home();
    let root: PathBuf = home.components().take(2).collect();
    let w = win::w(&root.display().to_string());
    let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
    if unsafe { win::GetDiskFreeSpaceExW(w.as_ptr(), &mut avail, &mut total, &mut free) } == 0 || total == 0 {
        return None;
    }
    let used = total - free;
    Some(format!("{} / {} ({}%) on {}", gib(used), gib(total), used * 100 / total, root.display().to_string().trim_end_matches('\\')))
}
#[cfg(not(windows))]
fn disk() -> Option<String> {
    None
}

/// KavIDE.exe is a window program: write to a pipe directly, else to the console
/// of whoever started it (kavsh, cmd, PowerShell), as UTF-16 so the cup looks right.
#[cfg(windows)]
fn write_out(s: &str) {
    use std::io::Write;
    unsafe {
        let h = win::GetStdHandle(-11i32 as u32);
        // FILE_TYPE_DISK = 1, FILE_TYPE_PIPE = 3
        if h != 0 && h != -1 && matches!(win::GetFileType(h), 1 | 3) {
            let mut o = std::io::stdout().lock();
            let _ = o.write_all(s.as_bytes());
            let _ = o.flush();
            return;
        }
        win::AttachConsole(u32::MAX);
        let name = win::w("CONOUT$");
        // GENERIC_READ | GENERIC_WRITE, FILE_SHARE_WRITE, OPEN_EXISTING
        let con = win::CreateFileW(name.as_ptr(), 0xC000_0000, 0x2, std::ptr::null(), 3, 0, 0);
        if con == -1 || con == 0 {
            return;
        }
        let mut mode = 0u32;
        if win::GetConsoleMode(con, &mut mode) != 0 {
            // ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING
            win::SetConsoleMode(con, mode | 0x1 | 0x4);
        }
        let u: Vec<u16> = s.replace('\n', "\r\n").encode_utf16().collect();
        let mut done = 0u32;
        win::WriteConsoleW(con, u.as_ptr(), u.len() as u32, &mut done, std::ptr::null());
    }
}
#[cfg(not(windows))]
fn write_out(s: &str) {
    print!("{s}");
}
