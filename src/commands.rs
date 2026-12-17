//! Commands (with VS Code ids) and customizable keybindings (data/keybindings.json).

use crate::{jsonc, paths};
use egui::{Event, Key, Modifiers};
use serde_json::Value;

pub struct Command {
    pub id: &'static str,
    pub title: &'static str,
    pub keys: &'static [&'static str],
    /// Only active while the text editor has focus.
    pub editor_only: bool,
}

const fn cmd(id: &'static str, title: &'static str, keys: &'static [&'static str]) -> Command {
    Command { id, title, keys, editor_only: false }
}
const fn ecmd(id: &'static str, title: &'static str, keys: &'static [&'static str]) -> Command {
    Command { id, title, keys, editor_only: true }
}

pub static COMMANDS: &[Command] = &[
    cmd("workbench.action.showCommands", "View: Show All Commands", &["alt+p"]),
    cmd("workbench.action.quickOpen", "Go to File...", &["alt+o", "ctrl+p"]),
    cmd("workbench.action.gotoLine", "Go to Line/Column...", &["alt+g", "ctrl+g"]),
    cmd("workbench.action.gotoSymbol", "Go to Symbol in Editor...", &["alt+shift+g"]),
    cmd("workbench.action.files.newUntitledFile", "File: New Untitled File", &["alt+n", "ctrl+n"]),
    cmd("workbench.action.files.openFile", "File: Open File...", &["ctrl+o"]),
    cmd("workbench.action.files.openFolder", "File: Open Folder...", &["alt+shift+o"]),
    cmd("workbench.action.closeFolder", "File: Close Folder", &[]),
    cmd("workbench.action.files.save", "File: Save", &["ctrl+s"]),
    cmd("workbench.action.files.saveAs", "File: Save As...", &["ctrl+shift+s"]),
    cmd("workbench.action.files.saveAll", "File: Save All", &["alt+s"]),
    cmd("workbench.action.files.revert", "File: Revert File", &[]),
    cmd("workbench.action.closeActiveEditor", "View: Close Editor", &["alt+w", "ctrl+w"]),
    cmd("workbench.action.closeAllEditors", "View: Close All Editors", &["alt+shift+w"]),
    cmd("workbench.action.closeOtherEditors", "View: Close Other Editors", &[]),
    cmd("workbench.action.reopenClosedEditor", "View: Reopen Closed Editor", &["alt+u"]),
    cmd("workbench.action.nextEditor", "View: Open Next Editor", &["alt+right", "ctrl+tab"]),
    cmd("workbench.action.previousEditor", "View: Open Previous Editor", &["alt+left", "ctrl+shift+tab"]),
    cmd("workbench.action.toggleSidebarVisibility", "View: Toggle Primary Side Bar Visibility", &["alt+b"]),
    cmd("workbench.action.toggleActivityBarVisibility", "View: Toggle Activity Bar Visibility", &[]),
    cmd("workbench.action.toggleStatusbarVisibility", "View: Toggle Status Bar Visibility", &[]),
    cmd("workbench.view.explorer", "View: Show Explorer", &["alt+1"]),
    cmd("workbench.view.search", "View: Show Search", &["alt+2", "ctrl+shift+f"]),
    cmd("workbench.view.run", "View: Show Run", &["alt+3"]),
    cmd("workbench.view.outline", "View: Show Outline", &[]),
    cmd("workbench.action.togglePanel", "View: Toggle Terminal Panel", &["alt+t"]),
    cmd("workbench.action.toggleMaximizedPanel", "View: Toggle Maximized Terminal", &["alt+m"]),
    cmd("workbench.actions.view.problems", "View: Show Problems", &["alt+e"]),
    cmd("workbench.action.output.toggleOutput", "View: Show Output", &["alt+shift+e"]),
    cmd("workbench.action.terminal.toggleTerminal", "View: Toggle Terminal", &["ctrl+`", "ctrl+oem_5"]),
    cmd("workbench.action.terminal.new", "Terminal: Create New Terminal", &["alt+shift+t"]),
    cmd("workbench.action.terminal.togglePosition", "Terminal: Move Right / Bottom (or drag its title bar)", &["alt+shift+p"]),
    cmd("kav.checkUpdate", "KavIDE: Check for Updates", &[]),
    cmd("kav.openTools", "Tools: Open Tools (Java & languages, install without admin rights)", &[]),
    cmd("kav.installTools", "Tools: Install All Missing Tools (no admin rights)", &[]),
    cmd("workbench.action.terminal.kill", "Terminal: Kill the Active Terminal Instance", &["alt+shift+x"]),
    cmd("workbench.action.terminal.next", "Terminal: Focus Next Terminal", &["alt+pagedown"]),
    cmd("workbench.action.terminal.prev", "Terminal: Focus Previous Terminal", &["alt+pageup"]),
    cmd("workbench.action.terminal.clear", "Terminal: Clear", &["alt+shift+c"]),
    cmd("workbench.action.openSettings", "Preferences: Open Settings (UI)", &["alt+,", "ctrl+,"]),
    cmd("workbench.action.openSettingsJson", "Preferences: Open User Settings (JSON)", &[]),
    cmd("workbench.action.openKeybindingsEditor", "Preferences: Controls (change shortcuts)", &["alt+k"]),
    cmd("workbench.action.openGlobalKeybindings", "Preferences: Open Keybindings File (JSON)", &[]),
    cmd("workbench.action.selectTheme", "Preferences: Color Theme", &["alt+c"]),
    cmd("workbench.action.openThemesFolder", "Preferences: Open Themes Folder", &[]),
    cmd("workbench.view.designer", "View: Show Designer (Themes, Fonts, Icons)", &["alt+4"]),
    cmd("workbench.action.toggleTuiMode", "View: Switch GUI / TUI (terminal) Mode", &["alt+shift+m"]),
    cmd("workbench.action.toggleFocusMode", "View: Toggle Focus Mode", &["alt+f"]),
    cmd("workbench.action.cycleStatusBarStyle", "View: Cycle Status Line Style (Classic / Nvim / Minimal)", &["alt+l"]),
    cmd("workbench.action.nextTheme", "Preferences: Next Color Theme", &["alt+shift+right"]),
    cmd("workbench.action.previousTheme", "Preferences: Previous Color Theme", &["alt+shift+left"]),
    cmd("workbench.action.showCheatsheet", "Help: Keyboard Shortcuts Cheatsheet", &["alt+h", "f1"]),
    cmd("workbench.action.cheatsheetWindow", "Help: Open Cheatsheet in Separate Window", &["alt+shift+h"]),
    cmd("workbench.action.createThemeFromCurrent", "Preferences: Create Theme From Current Theme", &[]),
    cmd("workbench.action.reloadThemes", "Preferences: Reload Themes", &[]),
    cmd("workbench.action.zoomIn", "View: Zoom In", &["ctrl+=", "ctrl+shift+=", "ctrl+numpad_add"]),
    cmd("workbench.action.zoomOut", "View: Zoom Out", &["ctrl+-", "ctrl+numpad_subtract"]),
    cmd("workbench.action.zoomReset", "View: Reset Zoom", &["ctrl+numpad0", "ctrl+0"]),
    cmd("editor.action.fontZoomIn", "Editor Font Zoom In", &["alt+plus", "alt+="]),
    cmd("editor.action.fontZoomOut", "Editor Font Zoom Out", &["alt+-"]),
    cmd("editor.action.fontZoomReset", "Editor Font Zoom Reset", &["alt+0"]),
    cmd("workbench.action.toggleFullScreen", "View: Toggle Full Screen", &["f11"]),
    cmd("editor.action.toggleWordWrap", "View: Toggle Word Wrap", &["alt+z"]),
    cmd("editor.action.toggleMinimap", "View: Toggle Minimap", &[]),
    cmd("editor.action.toggleRenderWhitespace", "View: Toggle Render Whitespace", &[]),
    cmd("editor.action.changeLanguageMode", "Change Language Mode", &[]),
    cmd("workbench.action.showWelcomePage", "Help: Welcome", &[]),
    cmd("workbench.action.showShortcuts", "Help: Keyboard Shortcuts Reference", &[]),
    cmd("workbench.action.about", "Help: About", &[]),
    cmd("workbench.action.quit", "File: Exit", &["ctrl+q"]),
    cmd("workbench.action.revealDataFolder", "Developer: Open Data Folder", &[]),
    ecmd("undo", "Undo", &["ctrl+z"]),
    ecmd("redo", "Redo", &["ctrl+y", "ctrl+shift+z"]),
    ecmd("actions.find", "Find", &["ctrl+f"]),
    ecmd("editor.action.startFindReplaceAction", "Replace", &["ctrl+h"]),
    ecmd("editor.action.nextMatchFindAction", "Find Next", &["f3"]),
    ecmd("editor.action.previousMatchFindAction", "Find Previous", &["shift+f3"]),
    ecmd("editor.action.commentLine", "Toggle Line Comment", &["ctrl+/", "ctrl+shift+7", "ctrl+oem_2"]),
    ecmd("editor.action.blockComment", "Toggle Block Comment", &["shift+alt+a"]),
    ecmd("editor.action.copyLinesDownAction", "Copy Line Down", &["shift+alt+down"]),
    ecmd("editor.action.copyLinesUpAction", "Copy Line Up", &["shift+alt+up"]),
    ecmd("editor.action.moveLinesDownAction", "Move Line Down", &["alt+down"]),
    ecmd("editor.action.moveLinesUpAction", "Move Line Up", &["alt+up"]),
    ecmd("editor.action.deleteLines", "Delete Line", &["alt+shift+d"]),
    ecmd("editor.action.insertLineAfter", "Insert Line Below", &["ctrl+enter"]),
    ecmd("editor.action.insertLineBefore", "Insert Line Above", &["ctrl+shift+enter"]),
    ecmd("editor.action.indentLines", "Indent Line", &["ctrl+]"]),
    ecmd("editor.action.outdentLines", "Outdent Line", &["ctrl+["]),
    ecmd("editor.action.triggerSuggest", "Trigger Suggest", &["ctrl+space"]),
    ecmd("editor.action.formatDocument", "Format Document", &["shift+alt+f"]),
    ecmd("editor.action.addSelectionToNextFindMatch", "Select Word / Find Next Occurrence", &["ctrl+d"]),
    ecmd("editor.action.jumpToBracket", "Go to Bracket", &["alt+j"]),
    ecmd("editor.action.transformToUppercase", "Transform to Uppercase", &["alt+shift+u"]),
    ecmd("editor.action.transformToLowercase", "Transform to Lowercase", &["alt+shift+l"]),
    ecmd("editor.action.trimTrailingWhitespace", "Trim Trailing Whitespace", &[]),
    ecmd("editor.action.goToDeclaration", "Go to Definition", &["f12", "alt+d"]),
    cmd("java.run", "Run: Run Project / File", &["alt+r", "f5"]),
    cmd("java.build", "Build: Build Project", &["alt+shift+b", "ctrl+shift+b"]),
    cmd("java.stop", "Run: Stop", &["alt+x", "shift+f5"]),
    cmd("run.file", "Run: Run Active File", &["alt+shift+r"]),
    cmd("java.newClass", "Java: New Java Class...", &["alt+shift+n"]),
    cmd("java.newProject", "Java: Create Java Project...", &[]),
    cmd("project.new", "Project: New Project...", &["ctrl+alt+n"]),
    cmd("project.open", "Project: Open Project...", &["ctrl+alt+o"]),
    cmd("java.rebuildIndex", "Java: Rebuild JDK Completion Index", &[]),
    cmd("java.showJdk", "Java: Show JDK Info", &[]),
];

pub fn find(id: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.id == id)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Combo {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Key,
}

fn parse_key(name: &str) -> Option<Key> {
    let n = name.to_lowercase();
    Some(match n.as_str() {
        "`" | "backtick" | "oem_3" => Key::Backtick,
        "oem_5" => Key::Backslash, // German '^' key position / '#' handled via physical keys
        "oem_2" => Key::Slash,
        "," | "comma" => Key::Comma,
        "." | "period" => Key::Period,
        "/" | "slash" => Key::Slash,
        "\\" | "backslash" => Key::Backslash,
        ";" | "semicolon" => Key::Semicolon,
        "'" | "quote" => Key::Quote,
        "[" => Key::OpenBracket,
        "]" => Key::CloseBracket,
        "=" | "equal" => Key::Equals,
        "-" | "minus" => Key::Minus,
        "+" | "plus" => Key::Plus,
        "numpad_add" => Key::Plus,
        "numpad_subtract" => Key::Minus,
        "numpad0" => Key::Num0,
        "space" => Key::Space,
        "enter" | "return" => Key::Enter,
        "tab" => Key::Tab,
        "escape" | "esc" => Key::Escape,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "insert" => Key::Insert,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "up" => Key::ArrowUp,
        "down" => Key::ArrowDown,
        "left" => Key::ArrowLeft,
        "right" => Key::ArrowRight,
        _ => {
            if let Some(f) = n.strip_prefix('f') {
                if let Ok(num) = f.parse::<u8>() {
                    return match num {
                        1 => Some(Key::F1), 2 => Some(Key::F2), 3 => Some(Key::F3), 4 => Some(Key::F4),
                        5 => Some(Key::F5), 6 => Some(Key::F6), 7 => Some(Key::F7), 8 => Some(Key::F8),
                        9 => Some(Key::F9), 10 => Some(Key::F10), 11 => Some(Key::F11), 12 => Some(Key::F12),
                        _ => None,
                    };
                }
            }
            if n.len() == 1 {
                return Key::from_name(&n.to_uppercase());
            }
            return Key::from_name(name);
        }
    })
}

pub fn parse_combo(s: &str) -> Option<Combo> {
    let mut c = Combo { ctrl: false, shift: false, alt: false, key: Key::Escape };
    let mut key = None;
    // split on '+' but allow "ctrl++"
    let lower = s.trim().to_lowercase();
    let mut parts: Vec<&str> = lower.split('+').collect();
    if lower.ends_with("++") {
        parts.retain(|p| !p.is_empty());
        parts.push("+");
    }
    for p in parts {
        match p.trim() {
            "ctrl" | "cmd" | "meta" => c.ctrl = true,
            "shift" => c.shift = true,
            "alt" | "option" => c.alt = true,
            "" => {}
            k => key = parse_key(k),
        }
    }
    c.key = key?;
    Some(c)
}

pub fn combo_label(c: &Combo) -> String {
    let mut s = String::new();
    if c.ctrl {
        s += "Ctrl+";
    }
    if c.shift {
        s += "Shift+";
    }
    if c.alt {
        s += "Alt+";
    }
    let k = match c.key {
        Key::Backtick => "`".to_string(),
        Key::Comma => ",".to_string(),
        Key::Slash => "/".to_string(),
        Key::Backslash => "\\".to_string(),
        Key::OpenBracket => "[".to_string(),
        Key::CloseBracket => "]".to_string(),
        Key::Equals => "=".to_string(),
        Key::Minus => "-".to_string(),
        Key::ArrowUp => "Up".to_string(),
        Key::ArrowDown => "Down".to_string(),
        Key::ArrowLeft => "Left".to_string(),
        Key::ArrowRight => "Right".to_string(),
        k => k.name().to_string(),
    };
    s + &k
}

pub struct Binding {
    pub chord: Vec<Combo>,
    pub command: String,
}

pub struct Keybindings {
    pub bindings: Vec<Binding>,
    pending: Option<(Combo, f64)>,
    pub error: Option<String>,
    pub pending_label: Option<String>,
}

const KEYBINDINGS_TEMPLATE: &str = r#"// Your own shortcuts. Easiest: Alt+K opens the Controls screen and writes this file for you.
// Format:
//   { "key": "ctrl+shift+r", "command": "java.run" }
//   { "key": "ctrl+k ctrl+r", "command": "workbench.action.terminal.new" }   (chords)
//   { "key": "f5", "command": "-java.run" }                                 (remove a default)
// All command ids can be found with Alt+P (the id is shown on the right side).
[
]
"#;

impl Keybindings {
    pub fn load() -> Self {
        let mut kb = Keybindings { bindings: Vec::new(), pending: None, error: None, pending_label: None };
        kb.reload();
        kb
    }

    pub fn reload(&mut self) {
        self.bindings.clear();
        self.error = None;
        for c in COMMANDS {
            for k in c.keys {
                if let Some(ch) = parse_chord(k) {
                    self.bindings.push(Binding { chord: ch, command: c.id.to_string() });
                }
            }
        }
        let path = paths::keybindings_file();
        if !path.exists() {
            let _ = std::fs::write(&path, KEYBINDINGS_TEMPLATE);
            return;
        }
        let txt = std::fs::read_to_string(&path).unwrap_or_default();
        match jsonc::parse(&txt) {
            Ok(Value::Array(items)) => {
                for it in items {
                    let key = it.get("key").and_then(Value::as_str).unwrap_or("");
                    let command = it.get("command").and_then(Value::as_str).unwrap_or("");
                    if let Some(removed) = command.strip_prefix('-') {
                        let ch = parse_chord(key);
                        self.bindings.retain(|b| !(b.command == removed && (key.is_empty() || Some(&b.chord) == ch.as_ref())));
                        continue;
                    }
                    match parse_chord(key) {
                        Some(ch) => {
                            // user binding overrides any default on the same keys
                            self.bindings.retain(|b| b.chord != ch);
                            self.bindings.insert(0, Binding { chord: ch, command: command.to_string() });
                        }
                        None => self.error = Some(format!("keybindings.json: invalid key '{key}'")),
                    }
                }
            }
            Ok(Value::Object(m)) if m.is_empty() => {}
            Ok(_) => self.error = Some("keybindings.json: root must be an array".into()),
            Err(e) => self.error = Some(format!("keybindings.json: {e}")),
        }
    }

    pub fn label(&self, command: &str) -> Option<String> {
        self.bindings.iter().find(|b| b.command == command).map(|b| {
            b.chord.iter().map(combo_label).collect::<Vec<_>>().join(" ")
        })
    }

    /// Consume matching key events and return the commands to run.
    pub fn process(&mut self, ctx: &egui::Context, editor_focused: bool) -> Vec<String> {
        let now = ctx.input(|i| i.time);
        if let Some((_, t)) = self.pending {
            if now - t > 3.0 {
                self.pending = None;
                self.pending_label = None;
            }
        }
        let mut fired = Vec::new();
        let mut alt_fired = false;
        let bindings = &self.bindings;
        let pending = &mut self.pending;
        let pending_label = &mut self.pending_label;
        ctx.input_mut(|i| {
            i.events.retain(|ev| {
                let Event::Key { key, physical_key, pressed: true, modifiers, .. } = ev else { return true };
                if matches!(key, Key::Escape) && pending.is_some() {
                    *pending = None;
                    *pending_label = None;
                    return false;
                }
                let m: &Modifiers = modifiers;
                let matches = |c: &Combo| {
                    c.ctrl == m.command && c.shift == m.shift && c.alt == m.alt
                        && (c.key == *key || Some(c.key) == *physical_key)
                };
                let active = |b: &Binding| {
                    let ed_only = find(&b.command).map(|c| c.editor_only).unwrap_or(false);
                    !ed_only || editor_focused
                };
                if let Some((first, _)) = *pending {
                    *pending = None;
                    *pending_label = None;
                    for b in bindings.iter() {
                        if b.chord.len() == 2 && b.chord[0] == first && matches(&b.chord[1]) && active(b) {
                            fired.push(b.command.clone());
                            return false;
                        }
                    }
                    return false;
                }
                // exact single-key binding (logical key preferred over physical)
                let mut hit: Option<&Binding> = None;
                for b in bindings.iter() {
                    if b.chord.len() == 1 && matches(&b.chord[0]) && active(b) {
                        if b.chord[0].key == *key {
                            hit = Some(b);
                            break;
                        }
                        if hit.is_none() {
                            hit = Some(b);
                        }
                    }
                }
                if let Some(b) = hit {
                    fired.push(b.command.clone());
                    if m.alt && !m.ctrl {
                        alt_fired = true;
                    }
                    return false;
                }
                for b in bindings.iter() {
                    if b.chord.len() == 2 && matches(&b.chord[0]) {
                        *pending = Some((b.chord[0], now));
                        *pending_label = Some(format!("({}) was pressed. Waiting for second key of chord...", combo_label(&b.chord[0])));
                        return false;
                    }
                }
                true
            });
            // Alt+letter also produces a text event on Windows - don't type the letter
            if alt_fired {
                i.events.retain(|ev| !matches!(ev, Event::Text(_)));
            }
        });
        fired
    }

    /// Single-combo shortcut of a command (first binding), as stored text, e.g. "alt+r".
    pub fn chord_text(&self, command: &str) -> Option<String> {
        self.bindings.iter().find(|b| b.command == command).map(|b| b.chord.iter().map(combo_text).collect::<Vec<_>>().join(" "))
    }

    /// Commands (other than `except`) that currently use exactly this key.
    pub fn users_of(&self, key: &str, except: &str) -> Vec<String> {
        let Some(ch) = parse_chord(key) else { return Vec::new() };
        self.bindings.iter().filter(|b| b.chord == ch && b.command != except).map(|b| b.command.clone()).collect()
    }
}

/// Text form of a combo that parse_combo understands.
pub fn combo_text(c: &Combo) -> String {
    let mut s = String::new();
    if c.ctrl {
        s += "ctrl+";
    }
    if c.shift {
        s += "shift+";
    }
    if c.alt {
        s += "alt+";
    }
    s + &key_text(c.key)
}

pub fn key_text(k: Key) -> String {
    match k {
        Key::Plus => "plus".into(),
        Key::Minus => "-".into(),
        Key::Equals => "=".into(),
        Key::ArrowUp => "up".into(),
        Key::ArrowDown => "down".into(),
        Key::ArrowLeft => "left".into(),
        Key::ArrowRight => "right".into(),
        k => k.name().to_lowercase(),
    }
}

/// Default keys of a command (as written in COMMANDS).
pub fn default_keys(command: &str) -> Vec<String> {
    find(command).map(|c| c.keys.iter().map(|k| k.to_string()).collect()).unwrap_or_default()
}

fn read_user_entries() -> Vec<Value> {
    let txt = std::fs::read_to_string(paths::keybindings_file()).unwrap_or_default();
    match jsonc::parse(&txt) {
        Ok(Value::Array(a)) => a,
        _ => Vec::new(),
    }
}

fn write_user_entries(entries: &[Value]) -> std::io::Result<()> {
    let mut out = String::from(KEYBINDINGS_TEMPLATE.trim_end_matches(|c| c == '\n' || c == '[' || c == ']'));
    out = out.trim_end().to_string();
    out.push_str("\n[\n");
    for (i, e) in entries.iter().enumerate() {
        out.push_str("  ");
        out.push_str(&serde_json::to_string(e).unwrap_or_default());
        if i + 1 < entries.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("]\n");
    std::fs::write(paths::keybindings_file(), out)
}

/// Give `command` exactly one key (None = no key at all). Writes keybindings.json.
pub fn set_user_binding(command: &str, key: Option<&str>) -> std::io::Result<()> {
    let neg = format!("-{command}");
    let mut e: Vec<Value> = read_user_entries()
        .into_iter()
        .filter(|v| {
            let c = v.get("command").and_then(Value::as_str).unwrap_or("");
            c != command && c != neg
        })
        .collect();
    let defaults = default_keys(command);
    let same_as_default = matches!(key, Some(k) if defaults.len() == 1 && parse_chord(&defaults[0]) == parse_chord(k));
    if !same_as_default {
        e.push(serde_json::json!({ "key": "", "command": neg }));
        if let Some(k) = key {
            e.push(serde_json::json!({ "key": k, "command": command }));
        }
    }
    write_user_entries(&e)
}

/// Back to the default keys of one command.
pub fn reset_user_binding(command: &str) -> std::io::Result<()> {
    let neg = format!("-{command}");
    let e: Vec<Value> = read_user_entries()
        .into_iter()
        .filter(|v| {
            let c = v.get("command").and_then(Value::as_str).unwrap_or("");
            c != command && c != neg
        })
        .collect();
    write_user_entries(&e)
}

pub fn reset_all_bindings() -> std::io::Result<()> {
    write_user_entries(&[])
}

/// Commands the user re-bound in keybindings.json.
pub fn customized() -> std::collections::HashSet<String> {
    read_user_entries()
        .iter()
        .filter_map(|v| v.get("command").and_then(Value::as_str))
        .map(|c| c.trim_start_matches('-').to_string())
        .collect()
}

fn parse_chord(s: &str) -> Option<Vec<Combo>> {
    let parts: Vec<Combo> = s.split_whitespace().filter_map(parse_combo).collect();
    if parts.is_empty() || parts.len() != s.split_whitespace().count() {
        None
    } else {
        Some(parts)
    }
}
