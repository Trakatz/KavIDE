//! `build`, `run` and `clean` for kavsh.
//!
//! `KavIDE.exe --plan <build|run|clean> [file] [args...]` prints a small sh script that
//! the kavsh functions `eval`. The programs then run as normal children of the shell:
//! keyboard input, colors and Ctrl+C work like in any Linux shell.

use crate::project::{self, Config};
use std::path::{Path, PathBuf};

/// 'text' for sh, with Linux-style slashes.
fn q(s: &str) -> String {
    format!("'{}'", s.replace('\\', "/").replace('\'', "'\\''"))
}

fn qp(p: &Path) -> String {
    q(&p.display().to_string())
}

/// Windows-style project command (from kav.json) -> sh: `build\x.exe` -> `build/x.exe`.
fn sh_line(line: &str) -> String {
    line.replace('\\', "/")
}

struct Plan {
    out: Vec<String>,
}

impl Plan {
    fn new() -> Plan {
        Plan { out: Vec::new() }
    }
    fn say(&mut self, msg: &str) {
        // cyan "==>" like build tools do
        self.out.push(format!("printf '\\033[1;36m==>\\033[0m %s\\n' {}", q(msg)));
    }
    fn fail(&mut self, msg: &str) {
        self.out.push(format!("printf '\\033[1;31merror:\\033[0m %s\\n' {} >&2", q(msg)));
        self.out.push("false".into());
    }
    fn cmd(&mut self, c: String) {
        self.out.push(c);
    }
    /// The script: stop at the first failing step, keep its exit code.
    fn script(&self) -> String {
        if self.out.is_empty() {
            return "true".into();
        }
        self.out.iter().map(|l| format!("{{ {l}; }}")).collect::<Vec<_>>().join(" && \\\n")
    }
}

fn project_root(cwd: &Path) -> Option<PathBuf> {
    cwd.ancestors().find(|d| d.join("kav.json").is_file()).map(Path::to_path_buf)
}

fn java_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if n != "build" && n != "out" && !n.starts_with('.') {
                java_sources(&p, out);
            }
        } else if p.extension().map(|x| x == "java").unwrap_or(false) {
            out.push(p);
        }
    }
}

struct JavaProject {
    out: PathBuf,
    classpath: Vec<PathBuf>,
    sources: Vec<PathBuf>,
}

fn java_project(root: &Path) -> JavaProject {
    let settings = crate::settings::Settings::load();
    let mut lay = crate::java::layout(root, &settings);
    // KavIDE projects build into build/classes
    if project::java_out(root).is_none() && root.join("kav.json").is_file() {
        lay.out = root.join("build").join("classes");
        lay.classpath[0] = lay.out.clone();
    }
    let mut sources = Vec::new();
    for r in &lay.src_roots {
        java_sources(r, &mut sources);
    }
    sources.sort();
    JavaProject { out: lay.out, classpath: lay.classpath, sources }
}

fn java_build(p: &mut Plan, root: &Path, jp: &JavaProject) -> bool {
    if jp.sources.is_empty() {
        p.fail("no .java files found (put them in src/)");
        return false;
    }
    let rel = |f: &Path| f.strip_prefix(root).unwrap_or(f).to_path_buf();
    p.say(&format!("javac  {} file(s) -> {}", jp.sources.len(), rel(&jp.out).display().to_string().replace('\\', "/")));
    let cp = crate::java::join_paths(&jp.classpath);
    let files: Vec<String> = jp.sources.iter().map(|f| qp(&rel(f))).collect();
    p.cmd(format!(
        "cd {} && mkdir -p {} && javac -encoding UTF-8 -g -d {} -cp {} {}",
        qp(root),
        qp(&rel(&jp.out)),
        qp(&rel(&jp.out)),
        q(&cp),
        files.join(" ")
    ));
    true
}

/// The class with main() to start: the one in `file`, else Main, else the first.
fn java_main(jp: &JavaProject, file: Option<&Path>) -> Option<String> {
    let main_of = |f: &Path| std::fs::read_to_string(f).ok().and_then(|t| crate::java::parse_source(&t).has_main);
    if let Some(f) = file {
        return main_of(f);
    }
    let mains: Vec<(PathBuf, String)> = jp.sources.iter().filter_map(|f| main_of(f).map(|m| (f.clone(), m))).collect();
    mains.iter().find(|(f, _)| f.file_stem().map(|s| s == "Main").unwrap_or(false)).or(mains.first()).map(|(_, m)| m.clone())
}

fn extra_args(args: &[String]) -> String {
    args.iter().map(|a| format!(" {}", q(a))).collect()
}

/// `build`: the whole project into build/.
fn plan_build(p: &mut Plan, cwd: &Path) {
    let Some(root) = project_root(cwd) else {
        p.fail("not inside a KavIDE project (no kav.json here or above). For one file: run <file>");
        return;
    };
    let cfg = Config::load(&root).unwrap_or_default();
    if cfg.language == "java" || cfg.language.is_empty() && root.join("src").is_dir() {
        let jp = java_project(&root);
        if java_build(p, &root, &jp) {
            p.say("build ok");
        }
        return;
    }
    if let Some(m) = cfg.template().and_then(project::missing_tool) {
        p.fail(&m);
        return;
    }
    let line = sh_line(&project::expand(&cfg.build, &root, &cfg));
    if line.trim().is_empty() {
        p.say(&format!("{} has nothing to build - just: run", cfg.name));
        return;
    }
    p.say(&format!("build {}", cfg.name));
    p.cmd(format!("cd {} && mkdir -p build && {line}", qp(&root)));
    p.say("build ok -> build/");
}

/// `run`: the project, or `run <file> [args]`: that file.
fn plan_run(p: &mut Plan, cwd: &Path, args: &[String]) {
    // run <file>: the first argument that is an existing file
    let file = args.first().map(|a| cwd.join(a)).filter(|f| f.is_file());
    let rest: &[String] = if file.is_some() { &args[1..] } else { args };
    let root = project_root(file.as_deref().and_then(Path::parent).unwrap_or(cwd));
    let ext = file.as_ref().and_then(|f| f.extension()).map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();

    // Java: build the project, then start the class
    let cfg = root.as_ref().and_then(|r| Config::load(r)).unwrap_or_default();
    let java_proj = root.is_some() && (cfg.language == "java" || cfg.language.is_empty() && ext == "java");
    if java_proj && (file.is_none() || ext == "java") {
        let root = root.unwrap();
        let jp = java_project(&root);
        if !java_build(p, &root, &jp) {
            return;
        }
        let Some(main) = java_main(&jp, file.as_deref()) else {
            p.fail(if file.is_some() { "this file has no main() method" } else { "no class with main() found" });
            return;
        };
        let cp = crate::java::join_paths(&jp.classpath);
        p.say(&format!("java {main}"));
        p.cmd(format!("java -Dfile.encoding=UTF-8 -Dstdout.encoding=UTF-8 -cp {} {main}{}", q(&cp), extra_args(rest)));
        return;
    }

    // other project languages: the project's run command
    if file.is_none() {
        let Some(root) = root else {
            p.fail("not inside a KavIDE project. Use: run <file> [args]");
            return;
        };
        if let Some(m) = cfg.template().and_then(project::missing_tool) {
            p.fail(&m);
            return;
        }
        let build = sh_line(&project::expand(&cfg.build, &root, &cfg));
        let run = sh_line(&project::expand(&cfg.run, &root, &cfg));
        if run.trim().is_empty() {
            p.fail("kav.json has no \"run\" command");
            return;
        }
        if run.starts_with("start ") {
            p.cmd(format!("cd {} && cmd.exe /C {}", qp(&root), q(&run)));
            return;
        }
        p.cmd(format!("cd {} && mkdir -p build", qp(&root)));
        if !build.trim().is_empty() && !cfg.run_builds {
            p.say(&format!("build {}", cfg.name));
            p.cmd(build);
        }
        p.say(&format!("run {}", cfg.name));
        p.cmd(format!("{run}{}", extra_args(rest)));
        return;
    }

    // a single file, by its type
    let file = file.unwrap();
    let f = qp(&file);
    let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "main".into());
    let dir = file.parent().unwrap_or(cwd).to_path_buf();
    let out_dir = root.as_ref().map(|r| r.join("build")).unwrap_or_else(|| dir.join("build"));
    let exe = qp(&out_dir.join(format!("{stem}.exe")));
    let mk = format!("mkdir -p {}", qp(&out_dir));
    let a = extra_args(rest);
    let line = match ext.as_str() {
        "java" => format!("java -Dfile.encoding=UTF-8 -Dstdout.encoding=UTF-8 {f}{a}"),
        "py" | "pyw" => format!("python {f}{a}"),
        "js" | "mjs" | "cjs" => format!("node {f}{a}"),
        "ts" => format!("{mk} && tsc --outDir {} {f} && node {}{a}", qp(&out_dir), qp(&out_dir.join(format!("{stem}.js")))),
        "c" => format!("{mk} && gcc -std=c17 -Wall -g {f} -o {exe} && {exe}{a}"),
        "cpp" | "cc" | "cxx" => format!("{mk} && g++ -std=c++20 -Wall -g {f} -o {exe} && {exe}{a}"),
        "rs" => format!("{mk} && rustc --edition 2021 {f} -o {exe} && {exe}{a}"),
        "go" => format!("go run {f}{a}"),
        "kt" | "kts" => {
            let jar = qp(&out_dir.join(format!("{stem}.jar")));
            format!("{mk} && kotlinc {f} -include-runtime -d {jar} && java -jar {jar}{a}")
        }
        "lua" => format!("lua {f}{a}"),
        "rb" => format!("ruby {f}{a}"),
        "php" => format!("php {f}{a}"),
        "dart" => format!("dart run {f}{a}"),
        "sh" | "bash" => format!("bash {f}{a}"),
        "ps1" => format!("powershell -NoProfile -ExecutionPolicy Bypass -File {f}{a}"),
        "cs" => match root {
            Some(r) => format!("cd {} && dotnet run{a}", qp(&r)),
            None => {
                p.fail("C# needs a project (dotnet new console) - create one with: kav new");
                return;
            }
        },
        "html" | "htm" => format!("cmd.exe /C start \"\" {f}"),
        "exe" | "bat" | "cmd" => format!("{f}{a}"),
        _ => {
            p.fail(&format!("don't know how to run .{ext} files"));
            return;
        }
    };
    p.say(&format!("run {}", file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
    p.cmd(line);
}

fn plan_clean(p: &mut Plan, cwd: &Path) {
    let Some(root) = project_root(cwd) else {
        p.fail("not inside a KavIDE project (no kav.json here or above)");
        return;
    };
    p.say(&format!("rm -rf {}/build", root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
    p.cmd(format!("rm -rf {}", qp(&root.join("build"))));
}

/// Entry point of `KavIDE.exe --plan <what> [args]`.
pub fn run(args: &[String]) {
    let cwd = std::env::current_dir().unwrap_or_default();
    let mut p = Plan::new();
    match args.first().map(String::as_str) {
        Some("build") => plan_build(&mut p, &cwd),
        Some("run") => plan_run(&mut p, &cwd, &args[1..]),
        Some("clean") => plan_clean(&mut p, &cwd),
        _ => p.fail("usage: build | run [file] [args] | clean"),
    }
    use std::io::Write;
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(p.script().as_bytes());
    let _ = o.flush();
}
