//! VS Code-like settings: a schema of known settings with defaults plus the user's
//! `data/settings.json`, which only stores overrides.

use crate::{jsonc, paths};
use serde_json::{Map, Value};

#[derive(Clone, Debug)]
pub enum Kind {
    Bool,
    Int { min: i64, max: i64 },
    Float { min: f64, max: f64 },
    Str,
    Enum(&'static [&'static str]),
    /// Enum whose options come from the loaded themes.
    Theme,
    /// Complex value; edited in settings.json.
    Object,
}

#[derive(Clone, Debug)]
pub struct Def {
    pub key: &'static str,
    pub category: &'static str,
    pub kind: Kind,
    pub default: Value,
    pub description: &'static str,
    pub common: bool,
}

impl Def {
    /// "editor.fontSize" -> ("Editor", "Font Size") like the VS Code settings UI.
    pub fn title(&self) -> (String, String) {
        let parts: Vec<&str> = self.key.split('.').collect();
        let last = humanize(parts[parts.len() - 1]);
        let prefix = parts[..parts.len() - 1].iter().map(|p| humanize(p)).collect::<Vec<_>>().join(" \u{203A} ");
        (prefix, last)
    }
}

fn humanize(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase());
        } else if c.is_uppercase() {
            out.push(' ');
            out.push(c);
        } else {
            out.push(c);
        }
    }
    out
}

pub const CATEGORIES: &[&str] = &["Commonly Used", "Editor", "Workbench", "Window", "Files", "Java", "Run", "Terminal", "Format"];

pub struct Settings {
    pub defs: Vec<Def>,
    user: Map<String, Value>,
    pub error: Option<String>,
    /// Incremented on every change so views can cheaply detect changes.
    pub version: u64,
}

fn def(key: &'static str, category: &'static str, kind: Kind, default: Value, description: &'static str) -> Def {
    Def { key, category, kind, default, description, common: false }
}

fn schema() -> Vec<Def> {
    use serde_json::json;
    use Kind::*;
    let e = "Editor";
    let w = "Workbench";
    let win = "Window";
    let f = "Files";
    let j = "Java";
    let r = "Run";
    let t = "Terminal";
    let fm = "Format";
    let mut v = vec![
        def("editor.fontFamily", e, Str, json!("Cascadia Mono, Consolas, Courier New"),
            "Controls the font family. Comma-separated list of installed font names (or paths to .ttf files); the first one found is used."),
        def("editor.fontSize", e, Int { min: 6, max: 72 }, json!(14), "Controls the font size in pixels."),
        def("editor.lineHeight", e, Float { min: 1.0, max: 3.0 }, json!(1.35), "Line height as a multiple of the font size."),
        def("editor.tabSize", e, Int { min: 1, max: 16 }, json!(4), "The number of spaces a tab is equal to."),
        def("editor.insertSpaces", e, Bool, json!(true), "Insert spaces when pressing Tab."),
        def("editor.wordWrap", e, Enum(&["off", "on"]), json!("off"), "Controls how lines should wrap."),
        def("editor.lineNumbers", e, Enum(&["on", "relative", "off"]), json!("on"), "Controls the display of line numbers."),
        def("editor.minimap.enabled", e, Bool, json!(false), "Controls whether the minimap is shown."),
        def("editor.minimap.scale", e, Int { min: 1, max: 3 }, json!(1), "Scale of the content drawn in the minimap."),
        def("editor.renderWhitespace", e, Enum(&["none", "boundary", "all"]), json!("none"), "Controls how the editor renders whitespace characters."),
        def("editor.renderLineHighlight", e, Bool, json!(true), "Highlight the line the cursor is on."),
        def("editor.guides.indentation", e, Bool, json!(true), "Render indent guides."),
        def("editor.matchBrackets", e, Bool, json!(true), "Highlight matching brackets."),
        def("editor.bracketPairColorization.enabled", e, Bool, json!(true), "Colorize bracket pairs by nesting level."),
        def("editor.autoClosingBrackets", e, Bool, json!(true), "Automatically close brackets and quotes."),
        def("editor.autoIndent", e, Bool, json!(true), "Keep and increase indentation when pressing Enter."),
        def("editor.occurrencesHighlight", e, Bool, json!(true), "Highlight occurrences of the word under the cursor."),
        def("editor.rulers", e, Int { min: 0, max: 400 }, json!(0), "Render a vertical ruler at this column (0 = off)."),
        def("editor.cursorStyle", e, Enum(&["line", "block", "underline"]), json!("line"), "Controls the cursor style."),
        def("editor.cursorBlinking", e, Bool, json!(true), "Controls whether the cursor blinks."),
        def("editor.suggestOnTriggerCharacters", e, Bool, json!(true), "Show suggestions automatically while typing (and after '.')."),
        def("editor.quickSuggestionsDelay", e, Int { min: 0, max: 2000 }, json!(60), "Delay in ms before suggestions are shown while typing."),
        def("editor.suggest.insertParentheses", e, Bool, json!(true), "Insert parentheses when accepting a method suggestion."),
        def("editor.suggest.maxVisibleSuggestions", e, Int { min: 3, max: 30 }, json!(12), "Maximum number of visible suggestions."),
        def("editor.formatOnSave", e, Bool, json!(false), "Also format when saving (normally only Shift+Alt+F formats, Alt+F in the terminal mode)."),
        def("format.braceStyle", fm, Enum(&["sameLine", "nextLine", "keep"]), json!("sameLine"), "Where the { goes: on the same line (Java style), on its own next line (C# style), or leave it as written."),
        def("format.spaceAfterKeywords", fm, Bool, json!(true), "if(x) -> if (x), also for, while, switch, catch."),
        def("format.spaceBeforeBraces", fm, Bool, json!(true), "){ -> ) {  and  }else -> } else."),
        def("format.spaceAfterCommas", fm, Bool, json!(true), "f(a,b) -> f(a, b), also after ; in for loops."),
        def("format.spaceAroundOperators", fm, Bool, json!(true), "x=a==b -> x = a == b (assignments, comparisons, && ||, lambdas ->)."),
        def("format.maxBlankLines", fm, Int { min: 0, max: 10 }, json!(1), "At most this many empty lines in a row."),
        def("format.trimTrailingWhitespace", fm, Bool, json!(true), "Remove spaces at the end of lines."),
        def("editor.scrollBeyondLastLine", e, Bool, json!(true), "Allow scrolling past the last line."),
        def("editor.mouseWheelZoom", e, Bool, json!(true), "Ctrl + mouse wheel zooms: editor font over the editor, terminal font over the terminal, whole UI elsewhere."),
        def("editor.smoothCaret", e, Bool, json!(true), "Animate the cursor when it moves."),
        def("editor.tokenColorCustomizations", e, Object, json!({}),
            "Overrides token colors of the current theme, e.g. { \"keyword\": \"#ff0000\", \"comment\": \"#55aa55\" }. Keys: keyword, type, function, string, number, comment, annotation, operator, constant, variable, property, tag, attribute, punctuation, heading."),

        def("workbench.colorTheme", w, Theme, json!("Midnight Blue"), "Specifies the color theme used in the workbench. Put your own (or VS Code) theme .json files into the themes folder."),
        def("workbench.colorCustomizations", w, Object, json!({}),
            "Overrides colors of the current theme using VS Code color ids, e.g. { \"statusBar.background\": \"#123456\", \"editor.background\": \"#000010\" }."),
        def("workbench.uiFontSize", w, Int { min: 9, max: 24 }, json!(13), "Font size of the user interface (menus, explorer, tabs)."),
        def("workbench.uiFontFamily", w, Str, json!("Segoe UI"), "Font of the user interface (installed font name or path to a .ttf file)."),
        def("workbench.sideBar.location", w, Enum(&["left", "right"]), json!("left"), "Controls the location of the side bar."),
        def("workbench.activityBar.visible", w, Bool, json!(true), "Controls the visibility of the activity bar."),
        def("workbench.statusBar.visible", w, Bool, json!(true), "Controls the visibility of the status bar."),
        def("workbench.statusBar.style", w, Enum(&["vscode", "nvim", "minimal"]), json!("vscode"), "Look of the status line: VS Code bar, Neovim/lualine-like segments with a mode indicator, or a minimal text line."),
        def("workbench.iconTheme", w, Enum(&["colored", "monochrome", "none"]), json!("colored"), "File icons in explorer, tabs and quick open."),
        def("workbench.animations", w, Enum(&["smooth", "subtle", "off"]), json!("smooth"), "Animations: fading hovers, sliding panels, smooth scrolling and a gliding cursor."),
        def("workbench.animationSpeed", w, Float { min: 0.25, max: 3.0 }, json!(1.0), "Speed factor for animations (higher = slower)."),
        def("workbench.uiFontOffset", w, Float { min: -0.4, max: 0.4 }, json!(0.0), "Extra vertical offset of the UI font. The font is already centered automatically from its metrics; use this only for fine tuning."),
        def("workbench.mode", w, Enum(&["gui", "tui"]), json!("gui"), "GUI: the normal window. TUI: everything becomes a keyboard-driven terminal-style screen (nvim-like editing, menus with W/A/S/D). Alt+Shift+M switches. At start KavIDE.exe opens the GUI and KavIDE-TUI.exe the TUI."),
        def("tui.theme", w, Enum(&["Midnight", "Ember", "Moss", "Amber", "Paper", "IDE theme"]), json!("Midnight"), "Color theme of the TUI mode."),
        def("tui.fontSize", w, Int { min: 9, max: 32 }, json!(15), "Font size of the TUI mode (every cell has the same size)."),
        def("tui.fontFamily", w, Str, json!(""), "Font of the TUI mode. Empty = a Nerd Font if one is installed, else the editor font."),
        def("tui.mouse", w, Bool, json!(true), "TUI mode: click to move the cursor, drag to select, wheel to scroll."),
        def("tui.tree", w, Bool, json!(false), "TUI mode: show the file tree next to the editor."),
        def("tui.vimMode", w, Bool, json!(false), "TUI mode: Vim-style Normal/Insert modes (Esc, i, :w ...). Off = always write mode, like a normal editor."),
        def("workbench.layout.style", w, Enum(&["cards", "flat"]), json!("cards"), "Cards: side bar and editor float as rounded cards with a small gap (calm, modern). Flat: classic edge-to-edge panels."),
        def("workbench.layout.gap", w, Int { min: 0, max: 20 }, json!(6), "Gap around the cards in the cards layout."),
        def("workbench.layout.radius", w, Int { min: 0, max: 20 }, json!(8), "Corner radius of the cards."),
        def("workbench.focusMode.hideActivityBar", w, Bool, json!(true), "Focus mode hides the activity bar."),
        def("workbench.focusMode.hideStatusBar", w, Bool, json!(false), "Focus mode hides the status line."),
        def("workbench.focusMode.hideTabs", w, Bool, json!(true), "Focus mode hides editor tabs and breadcrumbs."),
        def("workbench.focusMode.centerLayout", w, Bool, json!(false), "Focus mode indents the code towards the middle (line numbers stay at the window edge)."),
        def("workbench.focusMode.maxWidth", w, Int { min: 500, max: 3000 }, json!(1000), "Width of the centered editor in focus mode."),
        def("workbench.editor.breadcrumbs", w, Bool, json!(false), "Show the breadcrumbs bar above the editor."),
        def("workbench.editor.showIcons", w, Bool, json!(true), "Show file icons in editor tabs."),
        def("workbench.tree.indent", w, Int { min: 4, max: 40 }, json!(12), "Tree indentation in pixels."),
        def("workbench.tree.renderIndentGuides", w, Bool, json!(true), "Render indent guides in the explorer tree."),
        def("update.checkOnStartup", w, Bool, json!(true), "Look for a new KavIDE version at start. A popup asks before anything is downloaded."),
        def("update.skipVersion", w, Str, json!(""), "A version you chose to skip (\"Skip this version\" in the update popup)."),
        def("workbench.startupEditor", w, Enum(&["welcomePage", "none"]), json!("welcomePage"), "Show the start page (projects, new / open) when Kav starts."),
        def("workbench.panel.defaultLocation", w, Enum(&["bottom"]), json!("bottom"), "Location of the panel (terminal, problems, output)."),

        def("window.titleBarStyle", win, Enum(&["custom", "native"]), json!("custom"), "Custom VS Code-like title bar with menus, or the native Windows title bar. Requires restart."),
        def("window.zoomLevel", win, Float { min: 0.5, max: 3.0 }, json!(1.0), "Zoom factor of the whole window (Ctrl+= / Ctrl+-)."),
        def("window.restoreSession", win, Bool, json!(true), "Restore the last opened folder and editors on startup."),
        def("window.confirmBeforeClose", win, Bool, json!(true), "Ask before closing the window if there are unsaved files."),

        def("files.autoSave", f, Enum(&["off", "afterDelay", "onFocusChange"]), json!("off"), "Controls auto save of dirty editors."),
        def("files.autoSaveDelay", f, Int { min: 100, max: 60000 }, json!(1000), "Delay in ms after which a dirty editor is saved (afterDelay)."),
        def("files.eol", f, Enum(&["auto", "\n", "\r\n"]), json!("auto"), "Line ending for new files (auto = keep existing / platform default)."),
        def("files.trimTrailingWhitespace", f, Bool, json!(false), "Trim trailing whitespace when saving a file."),
        def("files.insertFinalNewline", f, Bool, json!(true), "Insert a final newline at the end of the file when saving."),
        def("files.exclude", f, Str, json!(".git, .svn, .hg, .DS_Store, Thumbs.db"), "Comma-separated file/folder names hidden in the explorer."),
        def("files.reloadOnExternalChange", f, Bool, json!(true), "Reload unmodified editors when the file was changed outside the IDE."),
        def("explorer.confirmDelete", f, Bool, json!(true), "Ask for confirmation when deleting a file (files are moved to the recycle bin)."),
        def("explorer.sortFoldersFirst", f, Bool, json!(true), "Sort folders before files in the explorer."),

        def("java.home", j, Str, json!(""), "Path to a JDK used to compile and run code. Empty = the portable jdk folder next to KavIDE.exe."),
        def("java.sourcePaths", j, Str, json!("src/main/java, src"), "Comma-separated source folders relative to the workspace. If none exists, the workspace root is used."),
        def("java.outputPath", j, Str, json!("out"), "Folder for compiled classes (relative to the workspace)."),
        def("java.classpath", j, Str, json!("lib/*"), "Additional classpath entries, comma-separated (dir/* adds all jars in dir)."),
        def("java.compilerArgs", j, Str, json!("-encoding UTF-8 -g"), "Extra arguments for javac."),
        def("java.diagnostics.enabled", j, Bool, json!(true), "Check Java files with javac while typing and show errors in the editor."),
        def("java.diagnostics.delay", j, Int { min: 200, max: 20000 }, json!(900), "Delay in ms after typing before the background compiler runs."),
        def("java.completion.autoImport", j, Bool, json!(true), "Add an import statement when accepting a class suggestion."),
        def("java.completion.jdkIndex", j, Bool, json!(true), "Index the JDK classes (once) for completion of classes, methods and fields."),

        def("run.saveBeforeRun", r, Bool, json!(true), "Save all files before running."),
        def("run.vmArgs", r, Str, json!(""), "Extra JVM arguments when running Java programs."),
        def("run.programArgs", r, Str, json!(""), "Arguments passed to the program."),
        def("run.executorMap", r, Object, json!({
            "python": "python \"$file\"",
            "javascript": "node \"$file\"",
            "typescript": "npx tsx \"$file\"",
            "powershell": "powershell -ExecutionPolicy Bypass -File \"$file\"",
            "bat": "cmd /c \"$file\"",
            "shell": "bash \"$file\"",
            "rust": "cargo run",
            "go": "go run \"$file\"",
            "c": "gcc \"$file\" -o \"$dir\\$name.exe\" && \"$dir\\$name.exe\"",
            "cpp": "g++ \"$file\" -o \"$dir\\$name.exe\" && \"$dir\\$name.exe\"",
            "lua": "lua \"$file\"",
            "ruby": "ruby \"$file\"",
            "php": "php \"$file\"",
            "kotlin": "kotlinc \"$file\" -include-runtime -d \"$dir\\$name.jar\" && java -jar \"$dir\\$name.jar\""
        }), "Command used to run a file per language ($file, $dir, $name, $workspace are replaced). Java uses the built-in compiler."),

        def("terminal.integrated.shell", t, Str, json!("kavsh"), "Shell of the integrated terminal. kavsh = KavIDE's own bash-like shell (busybox: ls, grep, sed, vi, ...) with a starship-style prompt (edit data/kavsh/prompt.json, own aliases in data/kavsh/kavshrc.sh). Or e.g. powershell.exe, pwsh.exe, cmd.exe, C:\\Program Files\\Git\\bin\\bash.exe."),
        def("terminal.integrated.shellArgs", t, Str, json!("-NoLogo"), "Arguments for the shell."),
        def("terminal.integrated.fontSize", t, Int { min: 6, max: 48 }, json!(13), "Font size of the terminal."),
        def("terminal.integrated.scrollback", t, Int { min: 100, max: 100000 }, json!(5000), "Number of lines kept in the terminal scrollback."),
        def("tools.portable", t, Bool, json!(true), "Use the portable toolchains in the tools folder next to KavIDE.exe (GCC, Python, Node, Rust, Go, .NET, Kotlin, Lua, Ruby, PHP, Dart, bash). They come first on PATH, so KavIDE works on any PC without installing anything. Needs a restart."),
        def("terminal.integrated.addJdkToPath", t, Bool, json!(true), "Put the portable JDK on PATH (and JAVA_HOME) inside the integrated terminal."),
        def("terminal.integrated.copyOnSelection", t, Bool, json!(true), "Copy selected terminal text to the clipboard automatically."),
        def("terminal.integrated.opacity", t, Float { min: 0.3, max: 1.0 }, json!(0.82), "Opacity of the terminal panel (1 = solid)."),
        def("terminal.integrated.frosted", t, Bool, json!(true), "Frosted-glass look for the terminal panel (floating, translucent, rounded)."),
        def("terminal.integrated.runInShell", t, Bool, json!(true), "Run/Build commands are typed into your shell instead of a separate run terminal."),
    ];
    for d in v.iter_mut() {
        d.common = matches!(
            d.key,
            "editor.fontSize" | "editor.fontFamily" | "editor.tabSize" | "editor.wordWrap" | "editor.minimap.enabled"
                | "workbench.colorTheme" | "files.autoSave" | "editor.cursorStyle" | "workbench.uiFontSize"
                | "terminal.integrated.shell" | "java.home"
        );
    }
    v
}

impl Settings {
    pub fn load() -> Self {
        let mut s = Settings { defs: schema(), user: Map::new(), error: None, version: 1 };
        s.read_file();
        s
    }

    fn read_file(&mut self) {
        self.error = None;
        let path = paths::settings_file();
        match std::fs::read_to_string(&path) {
            Ok(txt) => match jsonc::parse(&txt) {
                Ok(Value::Object(m)) => self.user = m,
                Ok(_) => self.error = Some("settings.json: root must be an object".into()),
                Err(e) => self.error = Some(format!("settings.json: {e}")),
            },
            Err(_) => {
                self.user = Map::new();
                self.user.insert("workbench.colorTheme".into(), Value::String("Midnight Blue".into()));
                self.save();
            }
        }
    }

    /// Reload after settings.json was edited by hand.
    pub fn reload(&mut self) {
        self.read_file();
        self.version += 1;
    }

    pub fn save(&mut self) {
        let txt = serde_json::to_string_pretty(&Value::Object(self.user.clone())).unwrap_or_default();
        if let Err(e) = std::fs::write(paths::settings_file(), txt + "\n") {
            self.error = Some(format!("Could not write settings.json: {e}"));
        }
    }

    pub fn def(&self, key: &str) -> Option<&Def> {
        self.defs.iter().find(|d| d.key == key)
    }

    pub fn raw(&self, key: &str) -> Value {
        if let Some(v) = self.user.get(key) {
            return v.clone();
        }
        self.def(key).map(|d| d.default.clone()).unwrap_or(Value::Null)
    }

    pub fn is_modified(&self, key: &str) -> bool {
        self.user.contains_key(key)
    }

    pub fn str(&self, key: &str) -> String {
        match self.raw(key) {
            Value::String(s) => s,
            Value::Null => String::new(),
            v => v.to_string(),
        }
    }

    pub fn bool(&self, key: &str) -> bool {
        match self.raw(key) {
            Value::Bool(b) => b,
            Value::String(s) => s == "true",
            _ => false,
        }
    }

    pub fn int(&self, key: &str) -> i64 {
        let v = match self.raw(key) {
            Value::Number(n) => n.as_f64().unwrap_or(0.0) as i64,
            Value::String(s) => s.trim().parse().unwrap_or(0),
            _ => 0,
        };
        match self.def(key).map(|d| &d.kind) {
            Some(Kind::Int { min, max }) => v.clamp(*min, *max),
            _ => v,
        }
    }

    pub fn float(&self, key: &str) -> f64 {
        let v = match self.raw(key) {
            Value::Number(n) => n.as_f64().unwrap_or(0.0),
            Value::String(s) => s.trim().parse().unwrap_or(0.0),
            _ => 0.0,
        };
        match self.def(key).map(|d| &d.kind) {
            Some(Kind::Float { min, max }) => v.clamp(*min, *max),
            _ => v,
        }
    }

    pub fn object(&self, key: &str) -> Map<String, Value> {
        match self.raw(key) {
            Value::Object(m) => m,
            _ => Map::new(),
        }
    }

    /// Comma separated list setting.
    pub fn list(&self, key: &str) -> Vec<String> {
        self.str(key).split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
    }

    pub fn set(&mut self, key: &str, value: Value) {
        let is_default = self.def(key).map(|d| d.default == value).unwrap_or(false);
        if is_default {
            self.user.remove(key);
        } else {
            self.user.insert(key.to_string(), value);
        }
        self.version += 1;
        self.save();
    }

    /// Write a value even if it equals the default (so it shows up in settings.json).
    pub fn set_force(&mut self, key: &str, value: Value) {
        self.user.insert(key.to_string(), value);
        self.version += 1;
        self.save();
    }

    pub fn reset(&mut self, key: &str) {
        if self.user.remove(key).is_some() {
            self.version += 1;
            self.save();
        }
    }
}
