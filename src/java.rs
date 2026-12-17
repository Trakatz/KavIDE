//! Java support: background compiler service (live diagnostics + builds), JDK index,
//! a tiny Java source parser for project symbols/local variables, and run helpers.

use crate::paths;
use std::collections::{BTreeSet, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

const SERVICE_SRC: &str = include_str!("../assets/KavJavaService.java");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug)]
pub struct Diag {
    pub severity: Severity,
    pub line: usize, // 1-based
    pub col: usize,  // 1-based
    pub start: i64,  // char offset or -1
    pub end: i64,
    pub message: String,
    pub file: PathBuf,
}

pub enum ServiceEvent {
    Ready(String),
    Diags { id: u64, ok: bool, diags: Vec<Diag> },
    Done(u64),
    Failed(String),
}

pub struct JavaService {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    pub rx: Receiver<ServiceEvent>,
    tx: Sender<ServiceEvent>,
    next_id: u64,
    pub ready: Option<String>,
    pub busy_check: Option<u64>,
}

impl JavaService {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        JavaService { child: None, stdin: None, rx, tx, next_id: 1, ready: None, busy_check: None }
    }

    pub fn running(&self) -> bool {
        self.stdin.is_some()
    }

    /// Compile the service once (into data/service) and start it.
    pub fn start(&mut self, java_home: &str, ctx: egui::Context) {
        if self.child.is_some() {
            return;
        }
        let dir = paths::data().join("service");
        let _ = std::fs::create_dir_all(&dir);
        let src = dir.join("KavJavaService.java");
        let class = dir.join("KavJavaService.class");
        let stale = std::fs::read_to_string(&src).map(|s| s != SERVICE_SRC).unwrap_or(true);
        let javac = paths::jdk_tool(java_home, "javac");
        let java = paths::jdk_tool(java_home, "java");
        let tx = self.tx.clone();
        if stale || !class.exists() {
            let _ = std::fs::write(&src, SERVICE_SRC);
            let mut c = Command::new(&javac);
            c.arg("-d").arg(&dir).arg(&src);
            paths::hide_console(&mut c);
            match c.output() {
                Ok(o) if o.status.success() => {}
                Ok(o) => {
                    let _ = tx.send(ServiceEvent::Failed(format!("Could not compile Java service: {}", String::from_utf8_lossy(&o.stderr))));
                    return;
                }
                Err(e) => {
                    let _ = tx.send(ServiceEvent::Failed(format!("No JDK found ({}): {e}. {}", javac.display(), crate::project::INSTALL_HINT)));
                    return;
                }
            }
        }
        let mut c = Command::new(&java);
        c.arg("-XX:+UseSerialGC").arg("-Xss4m").arg("-XX:TieredStopAtLevel=1").arg("-cp").arg(&dir).arg("KavJavaService");
        c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        paths::hide_console(&mut c);
        let mut child = match c.spawn() {
            Ok(ch) => ch,
            Err(e) => {
                let _ = tx.send(ServiceEvent::Failed(format!("Could not start Java service: {e}")));
                return;
            }
        };
        let stdout = child.stdout.take().unwrap();
        self.stdin = child.stdin.take();
        self.child = Some(child);
        std::thread::spawn(move || {
            let mut r = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                if r.read_line(&mut line).unwrap_or(0) == 0 {
                    let _ = tx.send(ServiceEvent::Failed("Java service stopped".into()));
                    break;
                }
                let l = line.trim_end();
                let parts: Vec<&str> = l.split(' ').collect();
                match parts.first().copied() {
                    Some("READY") => {
                        let _ = tx.send(ServiceEvent::Ready(parts.get(1).unwrap_or(&"").to_string()));
                    }
                    Some("DONE") => {
                        let _ = tx.send(ServiceEvent::Done(parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0)));
                    }
                    Some("DIAG") => {
                        let id = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
                        let n: usize = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
                        let ok = parts.get(3).map(|s| *s == "ok").unwrap_or(false);
                        let mut diags = Vec::new();
                        for _ in 0..n {
                            let mut dl = String::new();
                            if r.read_line(&mut dl).unwrap_or(0) == 0 {
                                break;
                            }
                            let f: Vec<&str> = dl.trim_end_matches(['\r', '\n']).split('\t').collect();
                            if f.len() < 6 {
                                continue;
                            }
                            diags.push(Diag {
                                severity: if f[0] == "ERROR" { Severity::Error } else { Severity::Warning },
                                line: f[1].parse().unwrap_or(0),
                                col: f[2].parse().unwrap_or(0),
                                start: f[3].parse().unwrap_or(-1),
                                end: f[4].parse().unwrap_or(-1),
                                message: f[5].replace("\\n", "\n").replace("\\\\", "\\"),
                                file: PathBuf::from(f.get(6).copied().unwrap_or("")),
                            });
                        }
                        let _ = tx.send(ServiceEvent::Diags { id, ok, diags });
                    }
                    _ => {}
                }
                ctx.request_repaint();
            }
        });
    }

    fn send(&mut self, s: &str) -> bool {
        if let Some(w) = self.stdin.as_mut() {
            if w.write_all(s.as_bytes()).and_then(|_| w.flush()).is_ok() {
                return true;
            }
        }
        self.stdin = None;
        self.child = None;
        false
    }

    pub fn check(&mut self, file: &Path, content: &str, sourcepath: &[PathBuf], classpath: &[PathBuf]) -> Option<u64> {
        let id = self.next_id;
        self.next_id += 1;
        let len = content.encode_utf16().count();
        let msg = format!(
            "CHECK {id}\n{}\n{}\n{}\n{len}\n{content}\n",
            join_paths(sourcepath),
            join_paths(classpath),
            file.display()
        );
        if self.send(&msg) {
            self.busy_check = Some(id);
            Some(id)
        } else {
            None
        }
    }

    pub fn build(&mut self, roots: &[PathBuf], classpath: &[PathBuf], out: &Path, args: &str) -> Option<u64> {
        let id = self.next_id;
        self.next_id += 1;
        let msg = format!("BUILD {id}\n{}\n{}\n{}\n{}\n", join_paths(roots), join_paths(classpath), out.display(), args.replace('\n', " "));
        if self.send(&msg) { Some(id) } else { None }
    }

    pub fn index(&mut self, out: &Path) -> Option<u64> {
        let id = self.next_id;
        self.next_id += 1;
        if self.send(&format!("INDEX {id}\n{}\n", out.display())) { Some(id) } else { None }
    }

    pub fn stop(&mut self) {
        let _ = self.send("QUIT 0\n");
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
        }
        self.stdin = None;
    }
}

impl Drop for JavaService {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn join_paths(p: &[PathBuf]) -> String {
    let sep = if cfg!(windows) { ";" } else { ":" };
    p.iter().map(|x| x.display().to_string()).collect::<Vec<_>>().join(sep)
}

// ---------------------------------------------------------------- project layout

pub struct Layout {
    pub root: PathBuf,
    pub src_roots: Vec<PathBuf>,
    pub out: PathBuf,
    pub classpath: Vec<PathBuf>,
}

pub fn layout(root: &Path, s: &crate::settings::Settings) -> Layout {
    let mut src_roots: Vec<PathBuf> = s.list("java.sourcePaths").iter().map(|p| root.join(p)).filter(|p| p.is_dir()).collect();
    if src_roots.is_empty() {
        src_roots.push(root.to_path_buf());
    }
    // a KavIDE project says where its classes go (build/classes)
    let out = root.join(crate::project::java_out(root).unwrap_or_else(|| s.str("java.outputPath")));
    let mut classpath = vec![out.clone()];
    for e in s.list("java.classpath") {
        let wildcard = e.ends_with("/*") || e.ends_with("\\*");
        let base = e.trim_end_matches('*').trim_end_matches(['/', '\\']);
        let p = if Path::new(base).is_absolute() { PathBuf::from(base) } else { root.join(base) };
        if wildcard {
            if let Ok(rd) = std::fs::read_dir(&p) {
                for f in rd.flatten() {
                    if f.path().extension().map(|x| x == "jar").unwrap_or(false) {
                        classpath.push(f.path());
                    }
                }
            }
        } else if p.exists() {
            classpath.push(p);
        }
    }
    Layout { root: root.to_path_buf(), src_roots, out, classpath }
}

/// For a file without a project: its folder is the source root.
pub fn single_layout(file: &Path) -> Layout {
    let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
    let out = paths::data().join("single-out");
    Layout { root: dir.clone(), src_roots: vec![dir], out: out.clone(), classpath: vec![out] }
}

// ---------------------------------------------------------------- JDK / project index

#[derive(Clone, Debug)]
pub enum MemberKind {
    Method,
    Field,
    Ctor,
}

#[derive(Clone, Debug)]
pub struct Member {
    pub name: String,
    pub kind: MemberKind,
    pub params: String,
    pub ret: String,
    pub is_static: bool,
    pub nparams: usize,
}

#[derive(Clone, Debug)]
pub struct ClassInfo {
    pub fqn: String,
    pub simple: String,
    pub pkg: String,
    pub kind: String,
    pub type_params: Vec<String>,
    pub supers: Vec<String>,
    pub members: Vec<Member>,
    pub from_project: bool,
}

#[derive(Default)]
pub struct JavaIndex {
    pub classes: Vec<ClassInfo>,
    by_fqn: HashMap<String, usize>,
    by_simple: HashMap<String, Vec<usize>>,
    pub packages: BTreeSet<String>,
}

impl JavaIndex {
    pub fn parse(text: &str) -> JavaIndex {
        let mut idx = JavaIndex::default();
        let mut cur: Option<ClassInfo> = None;
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f[0] {
                "C" if f.len() >= 5 => {
                    if let Some(c) = cur.take() {
                        idx.add(c);
                    }
                    let fqn = f[1].to_string();
                    let simple = fqn.rsplit('.').next().unwrap_or(&fqn).to_string();
                    // package = leading lowercase segments
                    let pkg = fqn.split('.').take_while(|s| s.chars().next().map(|c| c.is_lowercase()).unwrap_or(false)).collect::<Vec<_>>().join(".");
                    cur = Some(ClassInfo {
                        fqn,
                        simple,
                        pkg,
                        kind: f[2].to_string(),
                        type_params: f[3].split(',').filter(|s| !s.is_empty()).map(str::to_string).collect(),
                        supers: f[4].split(',').filter(|s| !s.is_empty()).map(str::to_string).collect(),
                        members: Vec::new(),
                        from_project: false,
                    });
                }
                "M" if f.len() >= 5 => {
                    if let Some(c) = cur.as_mut() {
                        c.members.push(Member {
                            name: f[1].into(),
                            kind: MemberKind::Method,
                            params: f[2].into(),
                            ret: f[3].into(),
                            is_static: f[4] == "s",
                            nparams: f.get(5).and_then(|s| s.parse().ok()).unwrap_or(0),
                        });
                    }
                }
                "F" if f.len() >= 4 => {
                    if let Some(c) = cur.as_mut() {
                        c.members.push(Member { name: f[1].into(), kind: MemberKind::Field, params: String::new(), ret: f[2].into(), is_static: f[3] == "s", nparams: 0 });
                    }
                }
                "K" => {
                    if let Some(c) = cur.as_mut() {
                        let p = f.get(1).copied().unwrap_or("").to_string();
                        let n = if p.is_empty() { 0 } else { p.split(',').count() };
                        let name = c.simple.clone();
                        c.members.push(Member { name, kind: MemberKind::Ctor, params: p, ret: String::new(), is_static: false, nparams: n });
                    }
                }
                _ => {}
            }
        }
        if let Some(c) = cur.take() {
            idx.add(c);
        }
        idx
    }

    pub fn add(&mut self, c: ClassInfo) {
        let i = self.classes.len();
        self.packages.insert(c.pkg.clone());
        self.by_fqn.insert(c.fqn.clone(), i);
        self.by_simple.entry(c.simple.clone()).or_default().push(i);
        self.classes.push(c);
    }

    pub fn get(&self, fqn: &str) -> Option<&ClassInfo> {
        self.by_fqn.get(fqn).map(|&i| &self.classes[i])
    }

    pub fn by_simple(&self, name: &str) -> Vec<&ClassInfo> {
        self.by_simple.get(name).map(|v| v.iter().map(|&i| &self.classes[i]).collect()).unwrap_or_default()
    }

    /// All members including inherited ones (walks the supertypes).
    pub fn all_members<'a>(&'a self, project: &'a [ClassInfo], start: &'a ClassInfo) -> Vec<&'a Member> {
        let mut out: Vec<&Member> = Vec::new();
        let mut seen_sig = std::collections::HashSet::new();
        let mut queue: Vec<&ClassInfo> = vec![start];
        let mut visited = std::collections::HashSet::new();
        while let Some(c) = queue.first().copied() {
            queue.remove(0);
            if !visited.insert(c.fqn.clone()) {
                continue;
            }
            for m in &c.members {
                if matches!(m.kind, MemberKind::Ctor) {
                    continue;
                }
                let sig = format!("{}({})", m.name, m.params);
                if seen_sig.insert(sig) {
                    out.push(m);
                }
            }
            for s in &c.supers {
                let found = project.iter().find(|p| &p.fqn == s || &p.simple == s).or_else(|| self.get(s)).or_else(|| self.by_simple(s).into_iter().next());
                if let Some(sc) = found {
                    queue.push(sc);
                }
            }
        }
        out
    }
}

/// Index file location; generated once by the Java service.
pub fn index_file() -> PathBuf {
    paths::data().join("jdk-index.txt")
}

pub fn load_index_async(tx: Sender<Arc<JavaIndex>>, ctx: egui::Context) {
    std::thread::spawn(move || {
        if let Ok(t) = std::fs::read_to_string(index_file()) {
            let idx = JavaIndex::parse(&t);
            let _ = tx.send(Arc::new(idx));
            ctx.request_repaint();
        }
    });
}

// ---------------------------------------------------------------- tiny Java parser

#[derive(Clone, Debug, PartialEq)]
pub enum JTok {
    Ident(String),
    Sym(char),
    Str,
    Num,
}

/// Tokenize Java source (skipping comments/strings) with char offsets.
pub fn lex(src: &str) -> Vec<(JTok, usize)> {
    let mut out = Vec::new();
    let cs: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '/' && i + 1 < cs.len() && cs[i + 1] == '/' {
            while i < cs.len() && cs[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && i + 1 < cs.len() && cs[i + 1] == '*' {
            i += 2;
            while i + 1 < cs.len() && !(cs[i] == '*' && cs[i + 1] == '/') {
                i += 1;
            }
            i += 2;
        } else if c == '"' || c == '\'' {
            let st = i;
            if c == '"' && i + 2 < cs.len() && cs[i + 1] == '"' && cs[i + 2] == '"' {
                i += 3;
                while i + 2 < cs.len() && !(cs[i] == '"' && cs[i + 1] == '"' && cs[i + 2] == '"') {
                    i += 1;
                }
                i += 3;
            } else {
                i += 1;
                while i < cs.len() && cs[i] != c && cs[i] != '\n' {
                    if cs[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
            }
            out.push((JTok::Str, st));
        } else if c.is_alphabetic() || c == '_' || c == '$' {
            let st = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_' || cs[i] == '$') {
                i += 1;
            }
            out.push((JTok::Ident(cs[st..i].iter().collect()), st));
        } else if c.is_ascii_digit() {
            let st = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '.' || cs[i] == '_') {
                i += 1;
            }
            out.push((JTok::Num, st));
        } else {
            out.push((JTok::Sym(c), i));
            i += 1;
        }
    }
    out
}

const MODIFIERS: &[&str] = &[
    "public", "private", "protected", "static", "final", "abstract", "native", "synchronized", "transient", "volatile",
    "strictfp", "default", "sealed", "non", "sealed", "record",
];

#[derive(Clone, Debug, Default)]
pub struct SourceInfo {
    pub package: String,
    pub imports: Vec<String>,
    pub classes: Vec<ClassInfo>,
    pub has_main: Option<String>,
    /// (name, start char, end char) of class/method bodies for outline/breadcrumbs
    pub symbols: Vec<Symbol>,
}

#[derive(Clone, Debug)]
pub struct Symbol {
    pub name: String,
    pub kind: &'static str,
    pub detail: String,
    pub start: usize,
    pub end: usize,
    pub depth: usize,
}

fn ident(t: &(JTok, usize)) -> Option<&str> {
    if let JTok::Ident(s) = &t.0 { Some(s.as_str()) } else { None }
}

/// Parse type text from tokens[a..b] (generics included) to a string.
fn type_text(toks: &[(JTok, usize)]) -> String {
    let mut s = String::new();
    for t in toks {
        match &t.0 {
            JTok::Ident(x) => {
                if s.ends_with(|c: char| c.is_alphanumeric()) {
                    s.push(' ');
                }
                s.push_str(x)
            }
            JTok::Sym(c) => {
                s.push(*c);
                if *c == ',' {
                    s.push(' ');
                }
            }
            _ => {}
        }
    }
    s
}

pub fn parse_source(src: &str) -> SourceInfo {
    let toks = lex(src);
    let mut info = SourceInfo::default();
    let n = toks.len();
    let mut i = 0;
    // stack of (class index in info.classes, brace depth of class body, symbol idx)
    let mut stack: Vec<(usize, i32, usize)> = Vec::new();
    let mut depth: i32 = 0;
    let mut stmt_start = 0usize;
    let mut method_stack: Vec<(i32, usize)> = Vec::new();
    while i < n {
        match &toks[i].0 {
            JTok::Ident(w) if depth == 0 && w == "package" => {
                let mut j = i + 1;
                let mut p = String::new();
                while j < n && toks[j].0 != JTok::Sym(';') {
                    if let Some(x) = ident(&toks[j]) {
                        p.push_str(x);
                    } else if toks[j].0 == JTok::Sym('.') {
                        p.push('.');
                    }
                    j += 1;
                }
                info.package = p;
                i = j;
                stmt_start = i + 1;
            }
            JTok::Ident(w) if depth == 0 && w == "import" => {
                let mut j = i + 1;
                let mut p = String::new();
                while j < n && toks[j].0 != JTok::Sym(';') {
                    match &toks[j].0 {
                        JTok::Ident(x) if x != "static" => p.push_str(x),
                        JTok::Sym('.') => p.push('.'),
                        JTok::Sym('*') => p.push('*'),
                        _ => {}
                    }
                    j += 1;
                }
                info.imports.push(p);
                i = j;
                stmt_start = i + 1;
            }
            JTok::Ident(w) if (w == "class" || w == "interface" || w == "enum" || w == "record")
                && i + 1 < n && ident(&toks[i + 1]).is_some()
                && (i == 0 || toks[i - 1].0 != JTok::Sym('.')) =>
            {
                let kind = w.clone();
                let name = ident(&toks[i + 1]).unwrap().to_string();
                let mut j = i + 2;
                let mut type_params = Vec::new();
                let mut supers = Vec::new();
                if j < n && toks[j].0 == JTok::Sym('<') {
                    let mut d = 0;
                    let mut expect = true;
                    while j < n {
                        match &toks[j].0 {
                            JTok::Sym('<') => d += 1,
                            JTok::Sym('>') => {
                                d -= 1;
                                if d == 0 {
                                    j += 1;
                                    break;
                                }
                            }
                            JTok::Sym(',') if d == 1 => expect = true,
                            JTok::Ident(x) if d == 1 && expect => {
                                type_params.push(x.clone());
                                expect = false;
                            }
                            _ => {}
                        }
                        j += 1;
                    }
                }
                // record components
                let mut record_fields = Vec::new();
                if kind == "record" && j < n && toks[j].0 == JTok::Sym('(') {
                    let st = j + 1;
                    let mut d = 1;
                    j += 1;
                    while j < n && d > 0 {
                        match toks[j].0 {
                            JTok::Sym('(') => d += 1,
                            JTok::Sym(')') => d -= 1,
                            _ => {}
                        }
                        j += 1;
                    }
                    for part in split_params(&toks[st..j - 1]) {
                        if part.len() >= 2 {
                            if let Some(pn) = ident(&part[part.len() - 1]) {
                                record_fields.push((pn.to_string(), type_text(&part[..part.len() - 1])));
                            }
                        }
                    }
                }
                let mut mode = "";
                while j < n && toks[j].0 != JTok::Sym('{') && toks[j].0 != JTok::Sym(';') {
                    if let Some(x) = ident(&toks[j]) {
                        match x {
                            "extends" | "implements" | "permits" => mode = x,
                            _ if mode == "extends" || mode == "implements" => {
                                if toks[j - 1].0 != JTok::Sym('.') && !matches!(toks.get(j - 1).map(|t| &t.0), Some(JTok::Sym('<'))) {
                                    supers.push(x.to_string());
                                } else if let Some(last) = supers.last_mut() {
                                    if toks[j - 1].0 == JTok::Sym('.') {
                                        last.push('.');
                                        last.push_str(x);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    if toks[j].0 == JTok::Sym('<') {
                        // skip generic args of supertypes
                        let mut d = 0;
                        while j < n {
                            match toks[j].0 {
                                JTok::Sym('<') => d += 1,
                                JTok::Sym('>') => {
                                    d -= 1;
                                    if d == 0 {
                                        break;
                                    }
                                }
                                _ => {}
                            }
                            j += 1;
                        }
                    }
                    j += 1;
                }
                let outer: Vec<String> = stack.iter().map(|(ci, _, _)| info.classes[*ci].simple.clone()).collect();
                let mut fqn = String::new();
                if !info.package.is_empty() {
                    fqn.push_str(&info.package);
                    fqn.push('.');
                }
                for o in &outer {
                    fqn.push_str(o);
                    fqn.push('.');
                }
                fqn.push_str(&name);
                if kind == "enum" {
                    supers.push("java.lang.Enum".into());
                } else if kind == "record" {
                    supers.push("java.lang.Record".into());
                } else if supers.is_empty() || kind == "interface" {
                    supers.push("java.lang.Object".into());
                }
                let mut ci = ClassInfo { fqn, simple: name.clone(), pkg: info.package.clone(), kind: kind.clone(), type_params, supers, members: Vec::new(), from_project: true };
                for (fname, ftype) in record_fields {
                    ci.members.push(Member { name: fname.clone(), kind: MemberKind::Method, params: String::new(), ret: ftype.clone(), is_static: false, nparams: 0 });
                    ci.members.push(Member { name: fname, kind: MemberKind::Field, params: String::new(), ret: ftype, is_static: false, nparams: 0 });
                }
                let sym_idx = info.symbols.len();
                info.symbols.push(Symbol { name: name.clone(), kind: if kind == "interface" { "interface" } else if kind == "enum" { "enum" } else { "class" }, detail: kind.clone(), start: toks[i].1, end: src.chars().count(), depth: stack.len() });
                info.classes.push(ci);
                if j < n && toks[j].0 == JTok::Sym('{') {
                    depth += 1;
                    stack.push((info.classes.len() - 1, depth, sym_idx));
                    // enum constants
                    if kind == "enum" {
                        let mut k = j + 1;
                        let mut expect = true;
                        while k < n && toks[k].0 != JTok::Sym(';') && toks[k].0 != JTok::Sym('}') {
                            match &toks[k].0 {
                                JTok::Ident(x) if expect => {
                                    let cl = info.classes.len() - 1;
                                    info.classes[cl].members.push(Member { name: x.clone(), kind: MemberKind::Field, params: String::new(), ret: name.clone(), is_static: true, nparams: 0 });
                                    expect = false;
                                }
                                JTok::Sym(',') => expect = true,
                                JTok::Sym('(') | JTok::Sym('{') => {
                                    let (o, c) = if toks[k].0 == JTok::Sym('(') { ('(', ')') } else { ('{', '}') };
                                    let mut d = 0;
                                    while k < n {
                                        if toks[k].0 == JTok::Sym(o) {
                                            d += 1;
                                        } else if toks[k].0 == JTok::Sym(c) {
                                            d -= 1;
                                            if d == 0 {
                                                break;
                                            }
                                        }
                                        k += 1;
                                    }
                                }
                                _ => {}
                            }
                            k += 1;
                        }
                        i = k;
                        stmt_start = k + 1;
                        continue;
                    }
                }
                i = j + 1;
                stmt_start = i;
                continue;
            }
            JTok::Sym('{') => {
                // method / constructor body at class level?
                if let Some(&(ci, cd, _)) = stack.last() {
                    if depth == cd {
                        if let Some((m, name_pos)) = member_decl(&toks[stmt_start..i], &info.classes[ci].simple) {
                            let detail = if matches!(m.kind, MemberKind::Ctor) { format!("({})", m.params) } else { format!("({}) : {}", m.params, m.ret) };
                            if m.name == "main" && m.is_static && m.params.contains("String") {
                                info.has_main = Some(info.classes[ci].fqn.clone());
                            }
                            info.symbols.push(Symbol { name: m.name.clone(), kind: if matches!(m.kind, MemberKind::Ctor) { "constructor" } else { "method" }, detail, start: toks[stmt_start + name_pos].1, end: toks[i].1, depth: stack.len() });
                            method_stack.push((depth + 1, info.symbols.len() - 1));
                            info.classes[ci].members.push(m);
                        }
                    }
                }
                depth += 1;
                stmt_start = i + 1;
            }
            JTok::Sym('}') => {
                if let Some(&(d, si)) = method_stack.last() {
                    if d == depth {
                        info.symbols[si].end = toks[i].1 + 1;
                        method_stack.pop();
                    }
                }
                if let Some(&(_, cd, si)) = stack.last() {
                    if cd == depth {
                        info.symbols[si].end = toks[i].1 + 1;
                        stack.pop();
                    }
                }
                depth -= 1;
                stmt_start = i + 1;
            }
            JTok::Sym(';') => {
                if let Some(&(ci, cd, _)) = stack.last() {
                    if depth == cd {
                        let stmt = &toks[stmt_start..i];
                        // abstract/interface method
                        if let Some((m, name_pos)) = member_decl(stmt, &info.classes[ci].simple) {
                            info.symbols.push(Symbol { name: m.name.clone(), kind: "method", detail: format!("({}) : {}", m.params, m.ret), start: toks[stmt_start + name_pos].1, end: toks[i].1, depth: stack.len() });
                            info.classes[ci].members.push(m);
                        } else {
                            for (f, pos) in field_decls(stmt) {
                                info.symbols.push(Symbol { name: f.name.clone(), kind: "field", detail: f.ret.clone(), start: toks[stmt_start + pos].1, end: toks[i].1, depth: stack.len() });
                                info.classes[ci].members.push(f);
                            }
                        }
                    }
                }
                stmt_start = i + 1;
            }
            JTok::Sym('@') => {
                // skip annotation (and its arguments) at statement start
                if i == stmt_start {
                    let mut j = i + 1;
                    while j < n && (ident(&toks[j]).is_some() || toks[j].0 == JTok::Sym('.')) {
                        j += 1;
                    }
                    if j < n && toks[j].0 == JTok::Sym('(') {
                        let mut d = 0;
                        while j < n {
                            match toks[j].0 {
                                JTok::Sym('(') => d += 1,
                                JTok::Sym(')') => {
                                    d -= 1;
                                    if d == 0 {
                                        j += 1;
                                        break;
                                    }
                                }
                                _ => {}
                            }
                            j += 1;
                        }
                    }
                    stmt_start = j;
                    i = j;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    info
}

fn split_params(toks: &[(JTok, usize)]) -> Vec<&[(JTok, usize)]> {
    let mut out = Vec::new();
    let mut d = 0;
    let mut st = 0;
    for (k, t) in toks.iter().enumerate() {
        match t.0 {
            JTok::Sym('<') | JTok::Sym('(') => d += 1,
            JTok::Sym('>') | JTok::Sym(')') => d -= 1,
            JTok::Sym(',') if d == 0 => {
                out.push(&toks[st..k]);
                st = k + 1;
            }
            _ => {}
        }
    }
    if st < toks.len() {
        out.push(&toks[st..]);
    }
    out
}

fn strip_modifiers(stmt: &[(JTok, usize)]) -> (usize, bool) {
    let mut k = 0;
    let mut is_static = false;
    while k < stmt.len() {
        match &stmt[k].0 {
            JTok::Ident(x) if MODIFIERS.contains(&x.as_str()) => {
                if x == "static" {
                    is_static = true;
                }
                k += 1;
            }
            JTok::Sym('-') => k += 1, // non-sealed
            JTok::Sym('@') => {
                k += 1;
                while k < stmt.len() && (ident(&stmt[k]).is_some() || stmt[k].0 == JTok::Sym('.')) {
                    k += 1;
                }
                if k < stmt.len() && stmt[k].0 == JTok::Sym('(') {
                    let mut d = 0;
                    while k < stmt.len() {
                        match stmt[k].0 {
                            JTok::Sym('(') => d += 1,
                            JTok::Sym(')') => {
                                d -= 1;
                                if d == 0 {
                                    k += 1;
                                    break;
                                }
                            }
                            _ => {}
                        }
                        k += 1;
                    }
                }
            }
            _ => break,
        }
    }
    (k, is_static)
}

/// Recognize "modifiers [<T>] Type name(params) [throws ...]" (method) or "Name(params)" (ctor).
fn member_decl(stmt: &[(JTok, usize)], class_name: &str) -> Option<(Member, usize)> {
    let (mut k, is_static) = strip_modifiers(stmt);
    if k < stmt.len() && stmt[k].0 == JTok::Sym('<') {
        let mut d = 0;
        while k < stmt.len() {
            match stmt[k].0 {
                JTok::Sym('<') => d += 1,
                JTok::Sym('>') => {
                    d -= 1;
                    if d == 0 {
                        k += 1;
                        break;
                    }
                }
                _ => {}
            }
            k += 1;
        }
    }
    let p = stmt.iter().position(|t| t.0 == JTok::Sym('('))?;
    if p == 0 || p < k {
        return None;
    }
    let name = ident(&stmt[p - 1])?;
    if matches!(name, "if" | "for" | "while" | "switch" | "catch" | "synchronized" | "return" | "new" | "try") {
        return None;
    }
    // params
    let mut d = 0;
    let mut e = p;
    while e < stmt.len() {
        match stmt[e].0 {
            JTok::Sym('(') => d += 1,
            JTok::Sym(')') => {
                d -= 1;
                if d == 0 {
                    break;
                }
            }
            _ => {}
        }
        e += 1;
    }
    let ptoks = &stmt[(p + 1).min(stmt.len())..e.min(stmt.len())];
    let parts = split_params(ptoks);
    let params = parts
        .iter()
        .map(|pt| {
            let (s, _) = strip_modifiers(pt);
            type_text(&pt[s..])
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let nparams = parts.iter().filter(|p| !p.is_empty()).count();
    // anything after ) other than throws ... means it's not a declaration (e.g. "foo(x) + 1")
    if e + 1 < stmt.len() && ident(&stmt[e + 1]) != Some("throws") && ident(&stmt[e + 1]) != Some("default") {
        return None;
    }
    let ret_toks = &stmt[k..p - 1];
    if ret_toks.is_empty() {
        if name == class_name {
            return Some((Member { name: name.to_string(), kind: MemberKind::Ctor, params, ret: String::new(), is_static: false, nparams }, p - 1));
        }
        return None;
    }
    if ret_toks.iter().any(|t| matches!(t.0, JTok::Sym('=') | JTok::Str | JTok::Num | JTok::Sym('(') | JTok::Sym(')'))) {
        return None;
    }
    let ret = type_text(ret_toks);
    Some((Member { name: name.to_string(), kind: MemberKind::Method, params, ret, is_static, nparams }, p - 1))
}

fn field_decls(stmt: &[(JTok, usize)]) -> Vec<(Member, usize)> {
    let (k, is_static) = strip_modifiers(stmt);
    let rest = &stmt[k..];
    let mut out = Vec::new();
    // Type name [= ...] {, name [= ...]}
    let parts = split_params(rest);
    let mut ty = String::new();
    for (pi, part) in parts.iter().enumerate() {
        let eq = part.iter().position(|t| t.0 == JTok::Sym('=')).unwrap_or(part.len());
        let decl = &part[..eq];
        if decl.is_empty() {
            continue;
        }
        let Some(name) = ident(&decl[decl.len() - 1]) else { continue };
        if pi == 0 {
            if decl.len() < 2 {
                return Vec::new();
            }
            ty = type_text(&decl[..decl.len() - 1]);
        }
        let offset = (part.as_ptr() as usize - stmt.as_ptr() as usize) / std::mem::size_of::<(JTok, usize)>() + decl.len() - 1;
        out.push((Member { name: name.to_string(), kind: MemberKind::Field, params: String::new(), ret: ty.clone(), is_static, nparams: 0 }, offset));
    }
    out
}

/// Local variables / parameters visible before `cursor` (char offset): name -> type.
pub fn locals_before(src: &str, cursor_char: usize) -> Vec<(String, String)> {
    let toks = lex(src);
    let mut out: Vec<(String, String)> = Vec::new();
    let end = toks.iter().position(|t| t.1 >= cursor_char).unwrap_or(toks.len());
    let t = &toks[..end];
    for k in 1..t.len() {
        let Some(name) = ident(&t[k]) else { continue };
        let next = toks.get(k + 1).map(|x| &x.0);
        let ok_next = matches!(next, Some(JTok::Sym('=')) | Some(JTok::Sym(';')) | Some(JTok::Sym(',')) | Some(JTok::Sym(':')) | Some(JTok::Sym(')')))
            || k + 1 == end;
        if !ok_next {
            continue;
        }
        // type ends at k-1: Ident, '>' or ']'
        let mut s = k;
        let prev = &t[k - 1].0;
        match prev {
            JTok::Ident(p) if !matches!(p.as_str(), "return" | "new" | "else" | "throw" | "case" | "package" | "import" | "class" | "extends" | "implements" | "instanceof") || p == "var" => {
                s = k - 1;
                while s >= 2 && t[s - 1].0 == JTok::Sym('.') && ident(&t[s - 2]).is_some() {
                    s -= 2;
                }
            }
            JTok::Sym('>') | JTok::Sym(']') => {
                // walk back over generics / arrays
                let mut d = 0;
                let mut j = k - 1;
                loop {
                    match t[j].0 {
                        JTok::Sym('>') | JTok::Sym(']') => d += 1,
                        JTok::Sym('<') | JTok::Sym('[') => d -= 1,
                        _ => {}
                    }
                    if d == 0 {
                        break;
                    }
                    if j == 0 {
                        break;
                    }
                    j -= 1;
                }
                if j >= 1 && ident(&t[j - 1]).is_some() {
                    s = j - 1;
                } else {
                    continue;
                }
            }
            _ => continue,
        }
        if s == k {
            continue;
        }
        // the token before the type must not be an identifier that makes this an expression (e.g. "a b")
        if s > 0 {
            match &t[s - 1].0 {
                JTok::Sym(c) if matches!(c, '(' | '{' | '}' | ';' | ',' | ':' | '<') => {}
                JTok::Ident(p) if MODIFIERS.contains(&p.as_str()) || p == "final" => {}
                JTok::Sym(')') => {}
                _ => continue,
            }
        }
        let first = ident(&t[s]).unwrap_or("");
        if !(first.chars().next().map(|c| c.is_uppercase()).unwrap_or(false)
            || matches!(first, "int" | "long" | "double" | "float" | "boolean" | "char" | "byte" | "short" | "var")
            || t.get(s + 1).map(|x| x.0 == JTok::Sym('.')).unwrap_or(false))
        {
            continue;
        }
        let mut ty = type_text(&t[s..k]);
        if ty == "var" {
            // var x = new Foo<>(...)  -> Foo
            if let (Some(JTok::Sym('=')), Some(JTok::Ident(nw)), Some(tn)) = (next, toks.get(k + 2).map(|x| &x.0), toks.get(k + 3)) {
                if nw == "new" {
                    if let Some(tn) = ident(tn) {
                        ty = tn.to_string();
                    }
                }
            } else if let (Some(JTok::Sym('=')), Some(JTok::Str)) = (next, toks.get(k + 2).map(|x| &x.0)) {
                ty = "String".into();
            }
        }
        out.retain(|(n, _)| n != name);
        out.push((name.to_string(), ty));
    }
    out
}

/// Strip generics/arrays from a type: "List<String>[]" -> "List"
pub fn raw_type(t: &str) -> String {
    let t = t.trim();
    let base = t.split('<').next().unwrap_or(t);
    let base = base.trim_end_matches("[]").trim_end_matches("...").trim();
    base.rsplit('.').next().unwrap_or(base).to_string()
}

/// Type arguments of "Map<String, List<Integer>>" -> ["String", "List<Integer>"]
pub fn type_args(t: &str) -> Vec<String> {
    let Some(st) = t.find('<') else { return Vec::new() };
    let Some(en) = t.rfind('>') else { return Vec::new() };
    if en <= st {
        return Vec::new();
    }
    let inner = &t[st + 1..en];
    let mut out = Vec::new();
    let mut d = 0;
    let mut cur = String::new();
    for c in inner.chars() {
        match c {
            '<' => {
                d += 1;
                cur.push(c)
            }
            '>' => {
                d -= 1;
                cur.push(c)
            }
            ',' if d == 0 => {
                out.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Project symbol cache: parse all .java files of the workspace (in a background thread).
pub fn scan_project(root: PathBuf, tx: Sender<Vec<(PathBuf, SourceInfo)>>, ctx: egui::Context) {
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let mut stack = vec![root];
        let mut count = 0;
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().to_string();
                if p.is_dir() {
                    if !name.starts_with('.') && name != "node_modules" && name != "target" && name != "build" && name != "out" {
                        stack.push(p);
                    }
                } else if name.ends_with(".java") {
                    if let Ok(src) = std::fs::read_to_string(&p) {
                        out.push((p, parse_source(&src)));
                        count += 1;
                        if count > 5000 {
                            break;
                        }
                    }
                }
            }
        }
        let _ = tx.send(out);
        ctx.request_repaint();
    });
}

/// Shared project symbols
pub type ProjectSymbols = Arc<Mutex<HashMap<PathBuf, SourceInfo>>>;
