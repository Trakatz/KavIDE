//! kavsh prompt: KavIDE's own starship-style prompt for the integrated shell.
//!
//! The shell calls `KavIDE.exe --prompt <exit-code>` for every prompt (see `kavsh_init`).
//! It prints two lines, like starship:
//!
//! ```text
//!  ~/Projects/Snake on  main via  25.0.1 ✘ 1
//! ❯
//! ```
//!
//! Everything is configurable in `data/kavsh/prompt.json` (written with the defaults on
//! first use): which modules in which order, symbols, colors and the folder depth.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The defaults; the user's prompt.json is merged over this.
fn defaults() -> Value {
    json!({
        "modules": ["directory", "git", "language", "status", "time"],
        "newline": true,
        "symbol": "❯",
        "error_symbol": "❯",
        "directory": { "truncate": 3, "home_symbol": "~", "color": "bold cyan", "icon": "\u{eaf7} " },
        "git": { "symbol": "\u{ea68} ", "color": "bold purple", "prefix": "on " },
        "language": { "color": "", "prefix": "via ", "show_version": true },
        "status": { "symbol": "✘ ", "color": "bold red" },
        "_help": "modules: directory git language status time. Colors: bold dimmed italic underline + black red green yellow blue purple cyan white (bright-*) or #rrggbb. language.color \"\" = own color per language.",
        "time": { "enabled": false, "format": "%H:%M", "color": "dimmed white", "prefix": "at " },
        "colors": { "symbol_ok": "bold green", "symbol_error": "bold red" }
    })
}

fn config_file() -> PathBuf {
    crate::paths::data().join("kavsh").join("prompt.json")
}

fn merge(base: &mut Value, over: &Value) {
    match (base, over) {
        (Value::Object(b), Value::Object(o)) => {
            for (k, v) in o {
                match b.get_mut(k) {
                    Some(bv) if bv.is_object() && v.is_object() => merge(bv, v),
                    _ => {
                        b.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (b, o) => *b = o.clone(),
    }
}

fn load_config() -> Value {
    let mut cfg = defaults();
    let f = config_file();
    match std::fs::read_to_string(&f) {
        Ok(t) => {
            if let Ok(v) = serde_json::from_str::<Value>(&crate::jsonc::strip(&t)) {
                merge(&mut cfg, &v);
            }
        }
        Err(_) => {
            let _ = std::fs::create_dir_all(f.parent().unwrap());
            let _ = std::fs::write(&f, serde_json::to_string_pretty(&defaults()).unwrap_or_default());
        }
    }
    cfg
}

/// "bold cyan" -> ANSI SGR, wrapped in \[ \] so the shell knows it takes no room.
fn style(spec: &str) -> String {
    let mut codes = Vec::new();
    for w in spec.split_whitespace() {
        let c = match w {
            "bold" => "1",
            "dimmed" => "2",
            "italic" => "3",
            "underline" => "4",
            "black" => "30",
            "red" => "31",
            "green" => "32",
            "yellow" => "33",
            "blue" => "34",
            "purple" | "magenta" => "35",
            "cyan" => "36",
            "white" => "37",
            "bright-black" => "90",
            "bright-red" => "91",
            "bright-green" => "92",
            "bright-yellow" => "93",
            "bright-blue" => "94",
            "bright-purple" => "95",
            "bright-cyan" => "96",
            _ if w.starts_with('#') && w.len() == 7 => {
                let h = |i: usize| u8::from_str_radix(&w[i..i + 2], 16).unwrap_or(255);
                codes.push(format!("38;2;{};{};{}", h(1), h(3), h(5)));
                continue;
            }
            _ => continue,
        };
        codes.push(c.to_string());
    }
    if codes.is_empty() {
        return String::new();
    }
    format!("\\[\x1b[{}m\\]", codes.join(";"))
}

const RESET: &str = "\\[\x1b[0m\\]";

fn paint(text: &str, spec: &str) -> String {
    format!("{}{text}{RESET}", style(spec))
}

fn s<'a>(v: &'a Value, path: &[&str], def: &'a str) -> &'a str {
    let mut cur = v;
    for p in path {
        match cur.get(p) {
            Some(x) => cur = x,
            None => return def,
        }
    }
    cur.as_str().unwrap_or(def)
}

// ------------------------------------------------------------------ modules

fn git_root(dir: &Path) -> Option<PathBuf> {
    dir.ancestors().find(|d| d.join(".git").exists()).map(Path::to_path_buf)
}

fn git_branch(root: &Path) -> Option<String> {
    let mut g = root.join(".git");
    if g.is_file() {
        // worktree / submodule: "gitdir: <path>"
        let t = std::fs::read_to_string(&g).ok()?;
        g = PathBuf::from(t.trim().strip_prefix("gitdir:")?.trim());
        if g.is_relative() {
            g = root.join(g);
        }
    }
    let head = std::fs::read_to_string(g.join("HEAD")).ok()?;
    let head = head.trim();
    Some(match head.strip_prefix("ref: refs/heads/") {
        Some(b) => b.to_string(),
        None => head.chars().take(7).collect(),
    })
}

fn directory(cfg: &Value, cwd: &Path) -> String {
    let n = cfg["directory"]["truncate"].as_u64().unwrap_or(3) as usize;
    let comps = |p: &Path| -> Vec<String> { p.components().map(|c| c.as_os_str().to_string_lossy().replace('\\', "")).filter(|c| !c.is_empty()).collect() };
    let mut parts: Vec<String>;
    let mut prefix = String::new();
    // inside a repo / KavIDE project: start at its folder (like starship's truncate_to_repo)
    let proj = git_root(cwd).or_else(|| cwd.ancestors().find(|d| d.join("kav.json").is_file()).map(Path::to_path_buf));
    if let Some(root) = proj.filter(|r| r.parent().is_some()) {
        let base = root.parent().unwrap();
        parts = comps(cwd.strip_prefix(base).unwrap_or(cwd));
    } else if let Some(rest) = std::env::var_os("USERPROFILE").map(PathBuf::from).and_then(|h| cwd.strip_prefix(&h).ok().map(Path::to_path_buf)) {
        prefix = s(cfg, &["directory", "home_symbol"], "~").to_string();
        parts = comps(&rest);
    } else {
        parts = comps(cwd);
        if let Some(first) = parts.first_mut() {
            // C: -> /c, like a Linux shell
            if first.ends_with(':') {
                *first = format!("/{}", first.trim_end_matches(':').to_lowercase());
            }
        }
        if parts.len() <= n {
            let p = parts.join("/");
            return paint(&format!("{}{}", s(cfg, &["directory", "icon"], ""), if p.is_empty() { "/".into() } else { p }), s(cfg, &["directory", "color"], "bold cyan"));
        }
    }
    let truncated = parts.len() > n;
    if truncated {
        parts = parts.split_off(parts.len() - n);
        prefix = "…".into();
    }
    let mut out = prefix;
    for p in parts {
        if !out.is_empty() {
            out.push('/');
        }
        out.push_str(&p);
    }
    if out.is_empty() {
        out = "/".into();
    }
    paint(&format!("{}{out}", s(cfg, &["directory", "icon"], "")), s(cfg, &["directory", "color"], "bold cyan"))
}

/// (language id, icon, tool, version args) for the project around `cwd`.
fn detect_language(cwd: &Path) -> Option<(&'static str, &'static str, &'static str, &'static [&'static str])> {
    // (id, icon + name, tool, version args); icons are codicons (bundled font)
    const LANGS: &[(&str, &str, &str, &[&str])] = &[
        ("java", "\u{ec15} java", "java", &["-version"]),
        ("rust", "\u{eae9} rust", "rustc", &["--version"]),
        ("go", "\u{eae9} go", "go", &["version"]),
        ("python", "\u{ec39} python", "python", &["--version"]),
        ("javascript", "\u{eae9} node", "node", &["--version"]),
        ("typescript", "\u{eae9} ts", "tsc", &["--version"]),
        ("csharp", "\u{eae9} .net", "dotnet", &["--version"]),
        ("c", "\u{eae9} c", "gcc", &["-dumpfullversion"]),
        ("cpp", "\u{eae9} c++", "g++", &["-dumpfullversion"]),
        ("kotlin", "\u{eae9} kotlin", "kotlinc", &["-version"]),
        ("lua", "\u{eae9} lua", "lua", &["-v"]),
        ("ruby", "\u{eb48} ruby", "ruby", &["--version"]),
        ("php", "\u{eae9} php", "php", &["--version"]),
        ("dart", "\u{eae9} dart", "dart", &["--version"]),
        ("shell", "\u{ea85} bash", "", &[]),
        ("powershell", "\u{ea85} pwsh", "", &[]),
        ("html", "\u{eac4} web", "", &[]),
    ];
    let by_id = |id: &str| LANGS.iter().find(|l| l.0 == id).copied();
    // 1. a KavIDE project says it in kav.json
    for d in cwd.ancestors().take(6) {
        if let Ok(t) = std::fs::read_to_string(d.join("kav.json")) {
            if let Some(l) = serde_json::from_str::<Value>(&t).ok().and_then(|v| v["language"].as_str().map(str::to_string)) {
                return by_id(&l);
            }
        }
    }
    // 2. marker files, like starship
    for d in cwd.ancestors().take(4) {
        let has = |f: &str| d.join(f).exists();
        let ext = |e: &str| std::fs::read_dir(d).map(|rd| rd.flatten().any(|x| x.path().extension().map(|x| x == e).unwrap_or(false))).unwrap_or(false);
        let id = if has("Cargo.toml") {
            "rust"
        } else if has("go.mod") {
            "go"
        } else if has("tsconfig.json") {
            "typescript"
        } else if has("package.json") {
            "javascript"
        } else if has("pom.xml") || has("build.gradle") || has("build.gradle.kts") || ext("java") {
            "java"
        } else if has("pyproject.toml") || has("requirements.txt") || ext("py") {
            "python"
        } else if ext("csproj") || ext("cs") {
            "csharp"
        } else if ext("kt") {
            "kotlin"
        } else if has("pubspec.yaml") || ext("dart") {
            "dart"
        } else if has("Gemfile") || ext("rb") {
            "ruby"
        } else if has("composer.json") || ext("php") {
            "php"
        } else if ext("lua") {
            "lua"
        } else if ext("cpp") || ext("hpp") {
            "cpp"
        } else if ext("c") {
            "c"
        } else {
            continue;
        };
        return by_id(id);
    }
    None
}

/// Tool versions are slow to ask for (javac/rustc take 50-300 ms), so they are cached
/// per tool path + file time in data/kavsh/versions.json.
fn tool_version(tool: &str, args: &[&str]) -> Option<String> {
    let exe = crate::project::which(tool)?;
    let stamp = std::fs::metadata(&exe).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let key = format!("{}|{stamp}", exe.display());
    let cache_f = crate::paths::data().join("kavsh").join("versions.json");
    let mut cache: Value = std::fs::read_to_string(&cache_f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}));
    if let Some(v) = cache.get(&key).and_then(Value::as_str) {
        return Some(v.to_string()).filter(|v| !v.is_empty());
    }
    let mut c = Command::new(&exe);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = c.output().ok()?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    // first thing that looks like a version number
    let v = text
        .split(|ch: char| !(ch.is_ascii_digit() || ch == '.'))
        .find(|w| w.contains('.') && w.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false))
        .map(|w| w.trim_end_matches('.').to_string())
        .unwrap_or_default();
    if let Some(o) = cache.as_object_mut() {
        o.insert(key, json!(v));
    }
    let _ = std::fs::create_dir_all(cache_f.parent().unwrap());
    let _ = std::fs::write(&cache_f, serde_json::to_string(&cache).unwrap_or_default());
    Some(v).filter(|v| !v.is_empty())
}

fn language(cfg: &Value, cwd: &Path) -> Option<String> {
    let (id, icon, tool, args) = detect_language(cwd)?;
    let mut text = icon.to_string();
    if cfg["language"]["show_version"].as_bool().unwrap_or(true) && !tool.is_empty() {
        if let Some(v) = tool_version(tool, args) {
            text.push(' ');
            text.push_str(&v);
        }
    }
    // "color": "" = each language in its own color (like the file icons)
    let own = match id {
        "java" => "bold #f0883e",
        "rust" => "bold #dea584",
        "go" => "bold #00add8",
        "python" => "bold #ffd43b",
        "javascript" => "bold #cbcb41",
        "typescript" => "bold #3178c6",
        "csharp" => "bold #8dc149",
        "c" => "bold #599eff",
        "cpp" => "bold #a074c4",
        "kotlin" => "bold #a97bff",
        "lua" => "bold #519aba",
        "ruby" => "bold #cc3e44",
        "php" => "bold #a074c4",
        "dart" => "bold #2cb7f6",
        "html" => "bold #e37933",
        _ => "bold green",
    };
    let col = match s(cfg, &["language", "color"], "") {
        "" => own,
        c => c,
    };
    Some(format!("{}{}", s(cfg, &["language", "prefix"], "via "), paint(&text, col)))
}

fn time_now(fmt: &str) -> String {
    // local time without a date crate: ask Windows
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct SystemTime {
            y: u16,
            mo: u16,
            dow: u16,
            d: u16,
            h: u16,
            mi: u16,
            s: u16,
            ms: u16,
        }
        extern "system" {
            fn GetLocalTime(st: *mut SystemTime);
        }
        let mut t = SystemTime::default();
        unsafe { GetLocalTime(&mut t) };
        return fmt
            .replace("%H", &format!("{:02}", t.h))
            .replace("%M", &format!("{:02}", t.mi))
            .replace("%S", &format!("{:02}", t.s))
            .replace("%d", &format!("{:02}", t.d))
            .replace("%m", &format!("{:02}", t.mo))
            .replace("%Y", &t.y.to_string());
    }
    #[allow(unreachable_code)]
    String::new()
}

/// Entry point of `KavIDE.exe --prompt <exit code>`.
pub fn run(args: &[String]) {
    let code: i32 = args.first().and_then(|c| c.parse().ok()).unwrap_or(0);
    let cfg = load_config();
    let cwd = std::env::current_dir().unwrap_or_default();
    let mut parts: Vec<String> = Vec::new();
    let modules: Vec<String> = cfg["modules"].as_array().map(|a| a.iter().filter_map(|m| m.as_str().map(str::to_string)).collect()).unwrap_or_default();
    for m in &modules {
        let part = match m.as_str() {
            "directory" => Some(directory(&cfg, &cwd)),
            "git" => git_root(&cwd).and_then(|r| git_branch(&r)).map(|b| format!("{}{}", s(&cfg, &["git", "prefix"], "on "), paint(&format!("{}{b}", s(&cfg, &["git", "symbol"], "")), s(&cfg, &["git", "color"], "bold purple")))),
            "language" => language(&cfg, &cwd),
            "status" if code != 0 => Some(paint(&format!("{}{code}", s(&cfg, &["status", "symbol"], "✘ ")), s(&cfg, &["status", "color"], "bold red"))),
            "time" if cfg["time"]["enabled"].as_bool().unwrap_or(false) => Some(format!("{}{}", s(&cfg, &["time", "prefix"], "at "), paint(&time_now(s(&cfg, &["time", "format"], "%H:%M")), s(&cfg, &["time", "color"], "dimmed white")))),
            _ => None,
        };
        if let Some(p) = part {
            parts.push(p);
        }
    }
    let (sym, col) = if code == 0 {
        (s(&cfg, &["symbol"], "❯"), s(&cfg, &["colors", "symbol_ok"], "bold green"))
    } else {
        (s(&cfg, &["error_symbol"], "❯"), s(&cfg, &["colors", "symbol_error"], "bold red"))
    };
    let sep = if cfg["newline"].as_bool().unwrap_or(true) { "\n" } else { " " };
    let line = format!("\n{}{sep}{} ", parts.join(" "), paint(sym, col));
    use std::io::Write;
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(line.as_bytes());
    let _ = o.flush();
}

/// The start-up script of kavsh (busybox ash in bash mode). Written fresh for every
/// terminal; the user's own additions go into data/kavsh/kavshrc.sh.
pub fn kavsh_init() -> Option<PathBuf> {
    let dir = crate::paths::data().join("kavsh");
    std::fs::create_dir_all(&dir).ok()?;
    let fwd = |p: &Path| p.display().to_string().replace('\\', "/");
    let exe = std::env::current_exe().ok()?;
    let user_rc = dir.join("kavshrc.sh");
    if !user_rc.exists() {
        let _ = std::fs::write(
            &user_rc,
            "# kavsh: your own settings (runs in every new KavIDE terminal)\n\
             # aliases, exports and functions like in ~/.bashrc, e.g.:\n\
             # alias gs='git status'\n\
             # export EDITOR=vi\n\
             # The prompt is set up in prompt.json next to this file.\n",
        );
    }
    let home = std::env::var("USERPROFILE").map(|h| h.replace('\\', "/")).unwrap_or_default();
    let init = format!(
        "# generated by KavIDE - edit kavshrc.sh instead\n\
         export KAV_EXE='{exe}'\n\
         export HOME='{home}'\n\
         export PS2='> '\n\
         export HISTFILE='{hist}'\n\
         export HISTFILESIZE=5000\n\
         export KAVSH_DIR='{kdir}'\n\
         export SHELL=bash\n\
         export TERM=xterm-256color\n\
         chcp.com 65001 >/dev/null 2>&1\n\
         alias ll='ls -lah'\n\
         alias la='ls -A'\n\
         alias l='ls -CF'\n\
         alias ls='ls --color=auto'\n\
         alias grep='grep --color=auto'\n\
         alias cls='clear'\n\
         alias ..='cd ..'\n\
         alias ...='cd ../..'\n\
         PS1='$(\"$KAV_EXE\" --prompt $?)'\n\
         {funcs}
         [ -f '{rc}' ] && . '{rc}'\n",
        exe = fwd(&exe),
        hist = fwd(&dir.join("history")),
        rc = fwd(&user_rc),
        home = home,
        kdir = fwd(&dir),
        funcs = KAVSH_FUNCS,
    );
    let f = dir.join("init.sh");
    std::fs::write(&f, init).ok()?;
    Some(f)
}

/// kavsh's own commands (run in a subshell, so `cd` inside them does not move you).
const KAVSH_FUNCS: &str = r#"
build() { ( eval "$("$KAV_EXE" --plan build "$@")" ); }
run() { ( eval "$("$KAV_EXE" --plan run "$@")" ); }
clean() { ( eval "$("$KAV_EXE" --plan clean "$@")" ); }
open() { cmd.exe /C start "" "${1:-.}"; }
neofetch() { "$KAV_EXE" --neofetch --shell kavsh "$@" | cat; }
alias xdg-open=open
alias explorer='open .'
help() {
  printf '\033[1;36mkavsh\033[0m - KavIDE shell (bash-like, busybox)\n\n'
  printf '  \033[1mbuild\033[0m              build the project into build/\n'
  printf '  \033[1mrun\033[0m [args]         build + start the project\n'
  printf '  \033[1mrun\033[0m <file> [args]  start one file (.java .py .c .rs .go .js .ts ...)\n'
  printf '  \033[1mclean\033[0m              delete build/\n'
  printf '  \033[1mopen\033[0m [path]        open in Windows (folder, html, image ...)\n'
  printf '  \033[1mneofetch\033[0m           this PC, KavIDE and its tools at a glance\n\n'
  printf '  ls ll la cd pwd cat less head tail grep find sed awk sort wc\n'
  printf '  cp mv rm mkdir touch tar unzip wget vi which env history clear\n\n'
  printf '  ~ = %s    / = drive root    ↑/↓ history    Tab completes\n' "$HOME"
  printf '  prompt: %s/prompt.json   own aliases: %s/kavshrc.sh\n' "$KAVSH_DIR" "$KAVSH_DIR"
}
printf '\033[2mkavsh - bash-like shell of KavIDE. Type help for its commands.\033[0m\n'
"#;

/// Program + args + extra env to start kavsh, if busybox is there.
pub fn kavsh_spawn() -> Option<(String, Vec<String>, Vec<(String, String)>)> {
    let bb = crate::paths::tools_dir()?.join("busybox").join("busybox.exe");
    if !bb.is_file() {
        return None;
    }
    let init = kavsh_init()?;
    Some((bb.display().to_string(), vec!["bash".into()], vec![("ENV".into(), init.display().to_string().replace('\\', "/"))]))
}

/// Is this shell setting kavsh?
pub fn is_kavsh(shell: &str) -> bool {
    let s = shell.trim().to_lowercase();
    s.is_empty() || s == "kavsh" || s == "kavsh.exe"
}
