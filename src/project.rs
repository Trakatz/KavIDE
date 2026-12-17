//! Projects: templates per language, the folder layout of a new project, the project file
//! `kav.json` and the build / run commands (the "build tools").
//!
//! New projects live in `<KavIDE folder>/Projects/<name>`.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub struct Template {
    /// language id (same as the editor's language id where there is one)
    pub id: &'static str,
    /// shown in the language dropdown
    pub name: &'static str,
    /// extra words the dropdown search finds ("cpp" finds C++)
    pub tags: &'static str,
    /// main file relative to the project root
    pub main: &'static str,
    /// its contents ($NAME = project name, $CRATE = lower-case name without spaces)
    pub code: &'static str,
    /// more files (path, contents)
    pub extra: &'static [(&'static str, &'static str)],
    /// build command, "" = nothing to build ($name, $sources, $root are replaced)
    pub build: &'static str,
    /// run command
    pub run: &'static str,
    /// the run command builds by itself (cargo run, dotnet run): no separate build before running
    pub run_builds: bool,
    /// program that has to be installed ("" = built in)
    pub tool: &'static str,
    /// what to do when it is missing
    pub install: &'static str,
    /// extensions of source files ($sources = all of them under src)
    pub sources: &'static [&'static str],
}

const T: Template = Template {
    id: "",
    name: "",
    tags: "",
    main: "",
    code: "",
    extra: &[],
    build: "",
    run: "",
    run_builds: false,
    tool: "",
    install: "",
    sources: &[],
};

pub static TEMPLATES: &[Template] = &[
    Template {
        id: "java",
        name: "Java",
        tags: "jdk jvm javac",
        main: "src/Main.java",
        code: "public class Main {\n    public static void main(String[] args) {\n        System.out.println(\"Hello from $NAME!\");\n    }\n}\n",
        // built in: the portable JDK compiles into build/classes
        ..T
    },
    Template {
        id: "c",
        name: "C",
        tags: "gcc clang mingw c17",
        main: "src/main.c",
        code: "#include <stdio.h>\n\nint main(void) {\n    printf(\"Hello from $NAME!\\n\");\n    return 0;\n}\n",
        build: "gcc -std=c17 -Wall -Wextra -g -Iinclude $sources -o \"build\\$name.exe\"",
        run: "\"build\\$name.exe\"",
        tool: "gcc",
        install: "Install a C compiler, e.g. MinGW-w64: scoop install mingw  (or winget install BrechtSanders.WinLibs.POSIX.UCRT)",
        sources: &["c"],
        ..T
    },
    Template {
        id: "cpp",
        name: "C++",
        tags: "cpp cplusplus g++ clang++ mingw c++20",
        main: "src/main.cpp",
        code: "#include <iostream>\n\nint main() {\n    std::cout << \"Hello from $NAME!\" << std::endl;\n    return 0;\n}\n",
        build: "g++ -std=c++20 -Wall -Wextra -g -Iinclude $sources -o \"build\\$name.exe\"",
        run: "\"build\\$name.exe\"",
        tool: "g++",
        install: "Install a C++ compiler, e.g. MinGW-w64: scoop install mingw  (or winget install BrechtSanders.WinLibs.POSIX.UCRT)",
        sources: &["cpp", "cc", "cxx"],
        ..T
    },
    Template {
        id: "csharp",
        name: "C#",
        tags: "csharp dotnet .net cs",
        main: "src/Program.cs",
        code: "Console.WriteLine(\"Hello from $NAME!\");\n",
        extra: &[
            ("$CRATE.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n    <TargetFramework>net8.0</TargetFramework>\n    <ImplicitUsings>enable</ImplicitUsings>\n    <Nullable>enable</Nullable>\n  </PropertyGroup>\n</Project>\n"),
            ("Directory.Build.props", "<Project>\n  <PropertyGroup>\n    <BaseOutputPath>build\\bin\\</BaseOutputPath>\n    <BaseIntermediateOutputPath>build\\obj\\</BaseIntermediateOutputPath>\n  </PropertyGroup>\n</Project>\n"),
        ],
        build: "dotnet build",
        run: "dotnet run",
        run_builds: true,
        tool: "dotnet",
        install: "Install the .NET SDK: winget install Microsoft.DotNet.SDK.8",
        sources: &["cs"],
        ..T
    },
    Template {
        id: "python",
        name: "Python",
        tags: "py python3",
        main: "src/main.py",
        code: "def main():\n    print(\"Hello from $NAME!\")\n\n\nif __name__ == \"__main__\":\n    main()\n",
        extra: &[("requirements.txt", "")],
        run: "python src\\main.py",
        tool: "python",
        install: "Install Python: winget install Python.Python.3.12",
        sources: &["py"],
        ..T
    },
    Template {
        id: "javascript",
        name: "JavaScript (Node.js)",
        tags: "js node nodejs npm",
        main: "src/main.js",
        code: "console.log(\"Hello from $NAME!\");\n",
        extra: &[("package.json", "{\n  \"name\": \"$CRATE\",\n  \"version\": \"1.0.0\",\n  \"main\": \"src/main.js\",\n  \"scripts\": { \"start\": \"node src/main.js\" }\n}\n")],
        run: "node src\\main.js",
        tool: "node",
        install: "Install Node.js: winget install OpenJS.NodeJS.LTS",
        sources: &["js", "mjs"],
        ..T
    },
    Template {
        id: "typescript",
        name: "TypeScript (Node.js)",
        tags: "ts tsc node",
        main: "src/main.ts",
        code: "const greeting: string = \"Hello from $NAME!\";\nconsole.log(greeting);\n",
        extra: &[
            ("tsconfig.json", "{\n  \"compilerOptions\": {\n    \"target\": \"ES2022\",\n    \"module\": \"commonjs\",\n    \"rootDir\": \"src\",\n    \"outDir\": \"build\",\n    \"strict\": true\n  },\n  \"include\": [\"src\"]\n}\n"),
            ("package.json", "{\n  \"name\": \"$CRATE\",\n  \"version\": \"1.0.0\",\n  \"main\": \"build/main.js\"\n}\n"),
        ],
        build: "tsc -p .",
        run: "node build\\main.js",
        tool: "tsc",
        install: "Install TypeScript: npm install -g typescript  (KavIDE's portable tools\\node already has it)",
        sources: &["ts"],
        ..T
    },
    Template {
        id: "rust",
        name: "Rust",
        tags: "rs cargo rustc",
        main: "src/main.rs",
        code: "fn main() {\n    println!(\"Hello from $NAME!\");\n}\n",
        extra: &[("Cargo.toml", "[package]\nname = \"$CRATE\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[[bin]]\nname = \"$CRATE\"\npath = \"src/main.rs\"\n")],
        build: "cargo build --target-dir build",
        run: "cargo run --target-dir build",
        run_builds: true,
        tool: "cargo",
        install: "Install Rust: winget install Rustlang.Rustup",
        sources: &["rs"],
        ..T
    },
    Template {
        id: "go",
        name: "Go",
        tags: "golang",
        main: "src/main.go",
        code: "package main\n\nimport \"fmt\"\n\nfunc main() {\n\tfmt.Println(\"Hello from $NAME!\")\n}\n",
        extra: &[("go.mod", "module $CRATE\n\ngo 1.21\n")],
        build: "go build -o \"build\\$name.exe\" ./src",
        run: "\"build\\$name.exe\"",
        tool: "go",
        install: "Install Go: winget install GoLang.Go",
        sources: &["go"],
        ..T
    },
    Template {
        id: "kotlin",
        name: "Kotlin",
        tags: "kt kotlinc jvm",
        main: "src/Main.kt",
        code: "fun main() {\n    println(\"Hello from $NAME!\")\n}\n",
        build: "kotlinc src -include-runtime -d \"build\\$name.jar\"",
        run: "java -jar \"build\\$name.jar\"",
        tool: "kotlinc",
        install: "Install the Kotlin compiler: scoop install kotlin  (Java comes with KavIDE)",
        sources: &["kt"],
        ..T
    },
    Template {
        id: "lua",
        name: "Lua",
        tags: "luajit",
        main: "src/main.lua",
        code: "print(\"Hello from $NAME!\")\n",
        run: "lua src\\main.lua",
        tool: "lua",
        install: "Install Lua: scoop install lua",
        sources: &["lua"],
        ..T
    },
    Template {
        id: "ruby",
        name: "Ruby",
        tags: "rb",
        main: "src/main.rb",
        code: "puts \"Hello from $NAME!\"\n",
        run: "ruby src\\main.rb",
        tool: "ruby",
        install: "Install Ruby: winget install RubyInstallerTeam.Ruby.3.3",
        sources: &["rb"],
        ..T
    },
    Template {
        id: "php",
        name: "PHP",
        tags: "php8",
        main: "src/main.php",
        code: "<?php\n\necho \"Hello from $NAME!\\n\";\n",
        run: "php src\\main.php",
        tool: "php",
        install: "Install PHP: scoop install php",
        sources: &["php"],
        ..T
    },
    Template {
        id: "dart",
        name: "Dart",
        tags: "flutter",
        main: "src/main.dart",
        code: "void main() {\n  print('Hello from $NAME!');\n}\n",
        run: "dart run src\\main.dart",
        tool: "dart",
        install: "Install Dart: winget install Google.DartSDK",
        sources: &["dart"],
        ..T
    },
    Template {
        id: "html",
        name: "Web (HTML, CSS, JavaScript)",
        tags: "html css js website browser",
        main: "src/index.html",
        code: "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n    <meta charset=\"UTF-8\">\n    <title>$NAME</title>\n    <link rel=\"stylesheet\" href=\"style.css\">\n</head>\n<body>\n    <h1>Hello from $NAME!</h1>\n    <script src=\"script.js\"></script>\n</body>\n</html>\n",
        extra: &[("src/style.css", "body {\n    font-family: sans-serif;\n    margin: 2rem;\n}\n"), ("src/script.js", "console.log(\"Hello from $NAME!\");\n")],
        run: "start \"\" \"src\\index.html\"",
        sources: &["html", "css", "js"],
        ..T
    },
    Template {
        id: "powershell",
        name: "PowerShell",
        tags: "ps1 pwsh script",
        main: "src/main.ps1",
        code: "Write-Host \"Hello from $NAME!\"\n",
        run: "powershell -NoProfile -ExecutionPolicy Bypass -File src\\main.ps1",
        sources: &["ps1"],
        ..T
    },
    Template {
        id: "shell",
        name: "Bash Script",
        tags: "sh bash shell",
        main: "src/main.sh",
        code: "#!/usr/bin/env bash\necho \"Hello from $NAME!\"\n",
        run: "bash src/main.sh",
        tool: "bash",
        install: "KavIDE's portable tools\\busybox has bash; or install Git for Windows: winget install Git.Git",
        sources: &["sh"],
        ..T
    },
];

pub fn template(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.id == id)
}

/// Languages matching a search (indexes into TEMPLATES), for the dropdown / list.
pub fn search(q: &str) -> Vec<usize> {
    let q = q.trim().to_lowercase();
    (0..TEMPLATES.len())
        .filter(|i| {
            let t = &TEMPLATES[*i];
            q.is_empty()
                || t.name.to_lowercase().contains(&q)
                || t.id.contains(&q)
                || t.tags.split(' ').any(|w| w.starts_with(&q))
                || crate::completion::fuzzy(&q, &t.name.to_lowercase()).is_some()
        })
        .collect()
}

/// Where new projects are created: `<KavIDE folder>/Projects`.
pub fn projects_dir() -> PathBuf {
    crate::paths::home().join("Projects")
}

/// Existing projects (folders in Projects), newest first, with their language.
pub fn list_projects() -> Vec<(PathBuf, String)> {
    list_projects_full().into_iter().map(|(p, l, _)| (p, l)).collect()
}

/// Projects with language and last change, newest first.
pub fn list_projects_full() -> Vec<(PathBuf, String, std::time::SystemTime)> {
    let mut v: Vec<(PathBuf, String, std::time::SystemTime)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(projects_dir()) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let lang = Config::load(&p).map(|c| c.language).unwrap_or_default();
            // newest of the folder, kav.json and src/
            let mt = |q: &Path| std::fs::metadata(q).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            let t = mt(&p).max(mt(&p.join("kav.json"))).max(mt(&p.join("src")));
            v.push((p, lang, t));
        }
    }
    v.sort_by(|a, b| b.2.cmp(&a.2));
    v
}

/// "5 min ago", "yesterday", ...
pub fn ago(t: std::time::SystemTime) -> String {
    let s = std::time::SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86399 => format!("{} h ago", s / 3600),
        86400..=172799 => "yesterday".into(),
        _ if s < 86400 * 30 => format!("{} days ago", s / 86400),
        _ if s < 86400 * 365 => format!("{} months ago", s / (86400 * 30)),
        _ => format!("{} years ago", s / (86400 * 365)),
    }
}

/// Rename a project folder (and its name in kav.json). Returns the new root.
pub fn rename(root: &Path, new_name: &str) -> Result<PathBuf, String> {
    let new_name = new_name.trim();
    let old = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if new_name == old {
        return Ok(root.to_path_buf());
    }
    if new_name.is_empty() {
        return Err("Enter a project name.".into());
    }
    if new_name.contains(['/', '\\']) {
        return Err("The name cannot contain slashes.".into());
    }
    let parent = root.parent().unwrap_or(Path::new("."));
    // only a case change: allowed (same folder on Windows)
    if !new_name.eq_ignore_ascii_case(&old) {
        if let Some(p) = crate::fileops::name_problem(parent, new_name, None) {
            return Err(p);
        }
    }
    let to = parent.join(new_name);
    crate::fileops::move_path(root, &to).map_err(|e| format!("Could not rename the project: {e}"))?;
    if let Some(mut c) = Config::load(&to) {
        c.name = new_name.to_string();
        let _ = save_config(&to, &c);
    }
    Ok(to)
}

/// Write name / language / build / run / runBuilds into kav.json (other keys stay).
pub fn save_config(root: &Path, c: &Config) -> Result<(), String> {
    let f = root.join("kav.json");
    let mut v: Value = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(&crate::jsonc::strip(&t)).ok()).unwrap_or_else(|| json!({}));
    if !v.is_object() {
        v = json!({});
    }
    v["name"] = json!(c.name);
    v["language"] = json!(c.language);
    v["build"] = json!(c.build);
    v["run"] = json!(c.run);
    if c.run_builds {
        v["runBuilds"] = json!(true);
    } else if let Some(o) = v.as_object_mut() {
        o.remove("runBuilds");
    }
    let text = serde_json::to_string_pretty(&v).unwrap_or_default();
    std::fs::write(f, format!("{text}\n")).map_err(|e| format!("Could not save kav.json: {e}"))
}

/// Lower-case name usable for Cargo / npm / go modules ("My Game" → "my-game").
pub fn crate_name(name: &str) -> String {
    let mut s: String = name.trim().chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "app".into() } else { s }
}

/// Problem with a project name, None = OK.
pub fn name_problem(name: &str) -> Option<String> {
    let t = name.trim();
    if t.is_empty() {
        return Some("Enter a project name.".into());
    }
    if t.contains(['/', '\\']) {
        return Some("The name cannot contain slashes.".into());
    }
    crate::fileops::name_problem(&projects_dir(), t, None)
}

/// The project file `kav.json` in a project root.
#[derive(Clone, Debug, Default)]
pub struct Config {
    pub name: String,
    pub language: String,
    pub build: String,
    pub run: String,
    pub run_builds: bool,
}

impl Config {
    pub fn load(root: &Path) -> Option<Config> {
        let text = std::fs::read_to_string(root.join("kav.json")).ok()?;
        let v: Value = serde_json::from_str(&crate::jsonc::strip(&text)).ok()?;
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let language = s("language");
        // missing "build"/"run" = the language's default commands
        let t = template(&language);
        let or_t = |k: &str, d: Option<&str>| if v.get(k).is_some() { s(k) } else { d.unwrap_or("").to_string() };
        Some(Config {
            name: s("name"),
            build: or_t("build", t.map(|t| t.build)),
            run: or_t("run", t.map(|t| t.run)),
            run_builds: v.get("runBuilds").and_then(Value::as_bool).unwrap_or(t.map(|t| t.run_builds).unwrap_or(false)),
            language,
        })
    }

    pub fn template(&self) -> Option<&'static Template> {
        template(&self.language)
    }
}

/// Folder for compiled Java classes of a KavIDE Java project (None = use the setting).
pub fn java_out(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join("kav.json")).ok()?;
    let v: Value = serde_json::from_str(&crate::jsonc::strip(&text)).ok()?;
    v.get("java.outputPath").and_then(Value::as_str).map(str::to_string)
}

/// Create a project folder with everything in it. Returns (root, main file).
/// Only the start file (and the template's extra files) are created: no extra folders,
/// the user makes the folders they want. Build output folders are created when building.
pub fn create(name: &str, lang: &str) -> Result<(PathBuf, PathBuf), String> {
    if let Some(p) = name_problem(name) {
        return Err(p);
    }
    let t = template(lang).ok_or_else(|| format!("Unknown language '{lang}'."))?;
    let name = name.trim();
    let root = projects_dir().join(name);
    let crate_n = crate_name(name);
    // C#: target the .NET that is really there (the portable SDK is newer than net8.0)
    let tfm = if lang == "csharp" { dotnet_tfm() } else { "net8.0".to_string() };
    let fill = |s: &str| s.replace("$NAME", name).replace("$CRATE", &crate_n).replace("net8.0", &tfm);
    let err = |e: std::io::Error| format!("Could not create the project: {e}");
    std::fs::create_dir_all(&root).map_err(err)?;
    let main = root.join(t.main);
    if let Some(par) = main.parent() {
        std::fs::create_dir_all(par).map_err(err)?;
    }
    std::fs::write(&main, fill(t.code)).map_err(err)?;
    for (p, c) in t.extra {
        let f = root.join(fill(p));
        if let Some(par) = f.parent() {
            std::fs::create_dir_all(par).map_err(err)?;
        }
        std::fs::write(f, fill(c)).map_err(err)?;
    }
    let mut cfg = json!({
        "name": name,
        "language": t.id,
        "build": t.build,
        "run": t.run,
    });
    if t.run_builds {
        cfg["runBuilds"] = json!(true);
    }
    if t.id == "java" {
        cfg["java.outputPath"] = json!("build/classes");
        cfg["build"] = json!("(built in: the portable JDK compiles src into build/classes)");
        cfg["run"] = json!("(built in: runs the class with main)");
    }
    let cfg_text = serde_json::to_string_pretty(&cfg).unwrap_or_default();
    std::fs::write(root.join("kav.json"), format!("{cfg_text}\n")).map_err(err)?;
    std::fs::write(root.join(".gitignore"), "build/\ntmp/\nlogs/\n").map_err(err)?;
    let howto = if t.id == "java" {
        "Run: F5 (or the Run button). Build: Ctrl+Shift+B. Classes go to build/classes.".to_string()
    } else {
        let mut s = String::new();
        if !t.build.is_empty() {
            s.push_str(&format!("Build (Ctrl+Shift+B):  {}\n", fill(t.build).replace("$name", name)));
        }
        s.push_str(&format!("Run (F5):  {}\n", fill(t.run).replace("$name", name)));
        s.push_str("\nThe commands are in kav.json and can be changed there.");
        s
    };
    let readme = format!("# {name}

Language: {}

{howto}
", t.name);
    std::fs::write(root.join("README.md"), readme).map_err(err)?;
    Ok((root, main))
}

/// Replace $name, $root and $sources in a build / run command.
pub fn expand(cmd: &str, root: &Path, cfg: &Config) -> String {
    let name = if cfg.name.is_empty() { root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() } else { cfg.name.clone() };
    let mut line = cmd.replace("$name", &name).replace("$root", &root.display().to_string());
    if line.contains("$sources") {
        let exts = cfg.template().map(|t| t.sources).unwrap_or(&[]);
        let mut files = Vec::new();
        collect_sources(&root.join("src"), exts, &mut files);
        files.sort();
        let list = files
            .iter()
            .map(|f| format!("\"{}\"", f.strip_prefix(root).unwrap_or(f).display()))
            .collect::<Vec<_>>()
            .join(" ");
        line = line.replace("$sources", &list);
    }
    line
}

fn collect_sources(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_sources(&p, exts, out);
        } else if p.extension().map(|x| exts.iter().any(|e| x.eq_ignore_ascii_case(e))).unwrap_or(false) {
            out.push(p);
        }
    }
}

/// `net10.0` etc. for the newest installed .NET SDK, else net8.0.
fn dotnet_tfm() -> String {
    let Some(exe) = which("dotnet") else { return "net8.0".into() };
    let mut c = std::process::Command::new(exe);
    c.arg("--version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c.output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().split('.').next().and_then(|m| m.parse::<u32>().ok()))
        .map(|m| format!("net{m}.0"))
        .unwrap_or_else(|| "net8.0".into())
}

/// Is a program on PATH? (tries PATHEXT on Windows)
pub fn which(tool: &str) -> Option<PathBuf> {
    if tool.is_empty() {
        return None;
    }
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT".into()).split(';').map(|s| s.to_lowercase()).collect()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&path) {
        for e in &exts {
            let p = dir.join(format!("{tool}{e}"));
            if p.is_file() {
                return Some(p);
            }
        }
        let p = dir.join(tool);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// The program the commands of a template need is missing: what to tell the user.
pub fn missing_tool(t: &Template) -> Option<String> {
    if t.tool.is_empty() || which(t.tool).is_some() {
        return None;
    }
    Some(format!("'{}' was not found. {}", t.tool, t.install))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(crate_name("My Game 2"), "my-game-2");
        assert_eq!(crate_name("  ---  "), "app");
        assert!(name_problem("").is_some());
        assert!(name_problem("a/b").is_some());
        for t in TEMPLATES {
            assert!(!t.main.is_empty() && !t.code.is_empty(), "{}", t.id);
        }
    }

    #[test]
    fn expand_sources() {
        let d = std::env::temp_dir().join(format!("kav-proj-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src/util")).unwrap();
        std::fs::write(d.join("src/main.c"), "").unwrap();
        std::fs::write(d.join("src/util/a.c"), "").unwrap();
        std::fs::write(d.join("src/util/a.h"), "").unwrap();
        let cfg = Config { name: "Demo".into(), language: "c".into(), ..Default::default() };
        let l = expand(template("c").unwrap().build, &d, &cfg);
        assert!(l.contains("\"src\\main.c\"") || l.contains("\"src/main.c\""), "{l}");
        assert!(l.contains("a.c") && !l.contains("a.h"), "{l}");
        assert!(l.contains("build\\Demo.exe"), "{l}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
