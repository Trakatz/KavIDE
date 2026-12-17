//! Color themes. The format is the VS Code theme format ("colors" + "tokenColors"),
//! so VS Code / VSCodium theme .json files can simply be dropped into the `themes` folder.

use crate::{jsonc, paths};
use egui::Color32;
use serde_json::{Map, Value};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tok {
    Text,
    Keyword,
    Type,
    Function,
    String,
    Number,
    Comment,
    Annotation,
    Operator,
    Punct,
    Constant,
    Variable,
    Property,
    Tag,
    Attribute,
    Heading,
    Escape,
    Bracket1,
    Bracket2,
    Bracket3,
}

pub const TOKS: &[Tok] = &[
    Tok::Text, Tok::Keyword, Tok::Type, Tok::Function, Tok::String, Tok::Number, Tok::Comment, Tok::Annotation,
    Tok::Operator, Tok::Punct, Tok::Constant, Tok::Variable, Tok::Property, Tok::Tag, Tok::Attribute, Tok::Heading,
    Tok::Escape, Tok::Bracket1, Tok::Bracket2, Tok::Bracket3,
];

impl Tok {
    pub fn key(self) -> &'static str {
        match self {
            Tok::Text => "text",
            Tok::Keyword => "keyword",
            Tok::Type => "type",
            Tok::Function => "function",
            Tok::String => "string",
            Tok::Number => "number",
            Tok::Comment => "comment",
            Tok::Annotation => "annotation",
            Tok::Operator => "operator",
            Tok::Punct => "punctuation",
            Tok::Constant => "constant",
            Tok::Variable => "variable",
            Tok::Property => "property",
            Tok::Tag => "tag",
            Tok::Attribute => "attribute",
            Tok::Heading => "heading",
            Tok::Escape => "escape",
            Tok::Bracket1 => "bracket1",
            Tok::Bracket2 => "bracket2",
            Tok::Bracket3 => "bracket3",
        }
    }

    /// TextMate scopes that represent this token kind (in priority order).
    fn scopes(self) -> &'static [&'static str] {
        match self {
            Tok::Text => &[],
            Tok::Keyword => &["keyword.control.java", "keyword.control", "storage.modifier.java", "keyword", "storage.type"],
            Tok::Type => &["entity.name.type.class.java", "entity.name.type", "support.class", "entity.name.class", "support.type", "storage.type.java"],
            Tok::Function => &["entity.name.function.java", "entity.name.function", "support.function", "meta.function-call"],
            Tok::String => &["string.quoted.double.java", "string.quoted.double", "string"],
            Tok::Number => &["constant.numeric.decimal.java", "constant.numeric", "constant"],
            Tok::Comment => &["comment.line.double-slash.java", "comment.line", "comment"],
            Tok::Annotation => &["storage.type.annotation.java", "storage.type.annotation", "meta.annotation", "meta.decorator", "entity.name.function.decorator", "punctuation.definition.annotation"],
            Tok::Operator => &["keyword.operator.java", "keyword.operator"],
            Tok::Punct => &["punctuation.separator", "punctuation"],
            Tok::Constant => &["constant.language.java", "constant.language", "variable.other.constant", "constant.other"],
            Tok::Variable => &["variable.other.readwrite", "variable.other", "variable"],
            Tok::Property => &["variable.other.object.property", "variable.other.property", "support.type.property-name.json", "support.type.property-name", "meta.object-literal.key"],
            Tok::Tag => &["entity.name.tag"],
            Tok::Attribute => &["entity.other.attribute-name"],
            Tok::Heading => &["markup.heading", "entity.name.section"],
            Tok::Escape => &["constant.character.escape"],
            Tok::Bracket1 | Tok::Bracket2 | Tok::Bracket3 => &[],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TokStyle {
    pub color: Color32,
    pub italic: bool,
    pub bold: bool,
}

#[derive(Clone)]
pub struct Theme {
    pub name: String,
    pub dark: bool,
    /// Where the theme came from (None = built in).
    pub file: Option<std::path::PathBuf>,
    colors: HashMap<String, Color32>,
    tokens: HashMap<Tok, TokStyle>,
}

pub fn parse_color(s: &str) -> Option<Color32> {
    let h = s.trim().strip_prefix('#')?;
    let hex = |i: usize, n: usize| u8::from_str_radix(&h[i..i + n], 16).ok();
    let d = |v: u8| v * 17;
    match h.len() {
        3 => Some(Color32::from_rgb(d(hex(0, 1)?), d(hex(1, 1)?), d(hex(2, 1)?))),
        4 => Some(Color32::from_rgba_unmultiplied(d(hex(0, 1)?), d(hex(1, 1)?), d(hex(2, 1)?), d(hex(3, 1)?))),
        6 => Some(Color32::from_rgb(hex(0, 2)?, hex(2, 2)?, hex(4, 2)?)),
        8 => Some(Color32::from_rgba_unmultiplied(hex(0, 2)?, hex(2, 2)?, hex(4, 2)?, hex(6, 2)?)),
        _ => None,
    }
}

pub fn color_hex(c: Color32) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    if a == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
    }
}

/// Default workbench colors (VS Code "Dark Modern" / "Light Modern" style) used when a theme
/// doesn't define a color.
fn base_colors(dark: bool) -> &'static [(&'static str, &'static str)] {
    if dark {
        &[
            ("foreground", "#cccccc"),
            ("descriptionForeground", "#9d9d9d"),
            ("errorForeground", "#f85149"),
            ("focusBorder", "#0078d4"),
            ("textLink.foreground", "#4daafc"),
            ("widget.shadow", "#00000066"),
            ("editor.background", "#1f1f1f"),
            ("editor.foreground", "#cccccc"),
            ("editorLineNumber.foreground", "#6e7681"),
            ("editorLineNumber.activeForeground", "#cccccc"),
            ("editor.lineHighlightBackground", "#ffffff0a"),
            ("editor.lineHighlightBorder", "#282828"),
            ("editor.selectionBackground", "#264f78"),
            ("editor.inactiveSelectionBackground", "#3a3d41"),
            ("editor.selectionHighlightBackground", "#add6ff26"),
            ("editor.wordHighlightBackground", "#575757b8"),
            ("editor.findMatchBackground", "#9e6a03"),
            ("editor.findMatchHighlightBackground", "#ea5c0055"),
            ("editorCursor.foreground", "#aeafad"),
            ("editorWhitespace.foreground", "#e3e4e229"),
            ("editorIndentGuide.background1", "#404040"),
            ("editorIndentGuide.activeBackground1", "#707070"),
            ("editorRuler.foreground", "#5a5a5a"),
            ("editorBracketMatch.background", "#0064001a"),
            ("editorBracketMatch.border", "#888888"),
            ("editorBracketHighlight.foreground1", "#ffd700"),
            ("editorBracketHighlight.foreground2", "#da70d6"),
            ("editorBracketHighlight.foreground3", "#179fff"),
            ("editorError.foreground", "#f14c4c"),
            ("editorWarning.foreground", "#cca700"),
            ("editorInfo.foreground", "#3794ff"),
            ("editorGutter.background", "#1f1f1f"),
            ("editorWidget.background", "#202020"),
            ("editorWidget.border", "#454545"),
            ("editorSuggestWidget.background", "#202020"),
            ("editorSuggestWidget.border", "#454545"),
            ("editorSuggestWidget.foreground", "#cccccc"),
            ("editorSuggestWidget.selectedBackground", "#04395e"),
            ("editorSuggestWidget.highlightForeground", "#2aaaff"),
            ("minimap.background", "#1f1f1f"),
            ("minimapSlider.background", "#79797933"),
            ("minimapSlider.hoverBackground", "#64646459"),
            ("scrollbarSlider.background", "#79797966"),
            ("scrollbarSlider.hoverBackground", "#646464b3"),
            ("scrollbarSlider.activeBackground", "#bfbfbf66"),
            ("activityBar.background", "#181818"),
            ("activityBar.foreground", "#d7d7d7"),
            ("activityBar.inactiveForeground", "#868686"),
            ("activityBar.activeBorder", "#0078d4"),
            ("activityBar.border", "#2b2b2b"),
            ("activityBarBadge.background", "#0078d4"),
            ("activityBarBadge.foreground", "#ffffff"),
            ("sideBar.background", "#181818"),
            ("sideBar.foreground", "#cccccc"),
            ("sideBar.border", "#2b2b2b"),
            ("sideBarTitle.foreground", "#cccccc"),
            ("sideBarSectionHeader.background", "#181818"),
            ("sideBarSectionHeader.foreground", "#cccccc"),
            ("sideBarSectionHeader.border", "#2b2b2b"),
            ("list.activeSelectionBackground", "#04395e"),
            ("list.activeSelectionForeground", "#ffffff"),
            ("list.inactiveSelectionBackground", "#37373d"),
            ("list.hoverBackground", "#2a2d2e"),
            ("list.focusOutline", "#0078d4"),
            ("list.highlightForeground", "#2aaaff"),
            ("tree.indentGuidesStroke", "#585858"),
            ("editorGroupHeader.tabsBackground", "#181818"),
            ("editorGroupHeader.tabsBorder", "#2b2b2b"),
            ("tab.activeBackground", "#1f1f1f"),
            ("tab.inactiveBackground", "#181818"),
            ("tab.hoverBackground", "#1f1f1f"),
            ("tab.activeForeground", "#ffffff"),
            ("tab.inactiveForeground", "#9d9d9d"),
            ("tab.activeBorderTop", "#0078d4"),
            ("tab.border", "#2b2b2b"),
            ("tab.unfocusedActiveBorderTop", "#2b2b2b"),
            ("breadcrumb.foreground", "#a9a9a9"),
            ("breadcrumb.focusForeground", "#e0e0e0"),
            ("titleBar.activeBackground", "#181818"),
            ("titleBar.activeForeground", "#cccccc"),
            ("titleBar.inactiveBackground", "#1f1f1f"),
            ("titleBar.border", "#2b2b2b"),
            ("menu.background", "#1f1f1f"),
            ("menu.foreground", "#cccccc"),
            ("menu.selectionBackground", "#0078d4"),
            ("menu.selectionForeground", "#ffffff"),
            ("menu.separatorBackground", "#454545"),
            ("menu.border", "#454545"),
            ("statusBar.background", "#181818"),
            ("statusBar.foreground", "#cccccc"),
            ("statusBar.border", "#2b2b2b"),
            ("statusBar.noFolderBackground", "#1f1f1f"),
            ("statusBarItem.hoverBackground", "#f1f1f133"),
            ("statusBarItem.remoteBackground", "#0078d4"),
            ("statusBarItem.remoteForeground", "#ffffff"),
            ("panel.background", "#181818"),
            ("panel.border", "#2b2b2b"),
            ("panelTitle.activeForeground", "#cccccc"),
            ("panelTitle.inactiveForeground", "#9d9d9d"),
            ("panelTitle.activeBorder", "#0078d4"),
            ("terminal.background", "#181818"),
            ("terminal.foreground", "#cccccc"),
            ("terminalCursor.foreground", "#cccccc"),
            ("terminal.selectionBackground", "#264f78"),
            ("terminal.ansiBlack", "#000000"),
            ("terminal.ansiRed", "#cd3131"),
            ("terminal.ansiGreen", "#0dbc79"),
            ("terminal.ansiYellow", "#e5e510"),
            ("terminal.ansiBlue", "#2472c8"),
            ("terminal.ansiMagenta", "#bc3fbc"),
            ("terminal.ansiCyan", "#11a8cd"),
            ("terminal.ansiWhite", "#e5e5e5"),
            ("terminal.ansiBrightBlack", "#666666"),
            ("terminal.ansiBrightRed", "#f14c4c"),
            ("terminal.ansiBrightGreen", "#23d18b"),
            ("terminal.ansiBrightYellow", "#f5f543"),
            ("terminal.ansiBrightBlue", "#3b8eea"),
            ("terminal.ansiBrightMagenta", "#d670d6"),
            ("terminal.ansiBrightCyan", "#29b8db"),
            ("terminal.ansiBrightWhite", "#e5e5e5"),
            ("input.background", "#313131"),
            ("input.foreground", "#cccccc"),
            ("input.border", "#3c3c3c"),
            ("input.placeholderForeground", "#989898"),
            ("inputOption.activeBackground", "#2489db82"),
            ("inputOption.activeBorder", "#2488db"),
            ("dropdown.background", "#313131"),
            ("dropdown.border", "#3c3c3c"),
            ("checkbox.background", "#313131"),
            ("checkbox.border", "#3c3c3c"),
            ("button.background", "#0078d4"),
            ("button.foreground", "#ffffff"),
            ("button.hoverBackground", "#026ec1"),
            ("button.secondaryBackground", "#313131"),
            ("button.secondaryForeground", "#cccccc"),
            ("quickInput.background", "#222222"),
            ("quickInput.foreground", "#cccccc"),
            ("quickInputList.focusBackground", "#04395e"),
            ("badge.background", "#616161"),
            ("badge.foreground", "#f8f8f8"),
            ("settings.modifiedItemIndicator", "#0078d4"),
            ("settings.headerForeground", "#ffffff"),
            ("sash.hoverBorder", "#0078d4"),
            ("welcomePage.tileBackground", "#2b2b2b"),
        ]
    } else {
        &[
            ("foreground", "#3b3b3b"),
            ("descriptionForeground", "#717171"),
            ("errorForeground", "#f85149"),
            ("focusBorder", "#005fb8"),
            ("textLink.foreground", "#005fb8"),
            ("widget.shadow", "#00000029"),
            ("editor.background", "#ffffff"),
            ("editor.foreground", "#3b3b3b"),
            ("editorLineNumber.foreground", "#6e7681"),
            ("editorLineNumber.activeForeground", "#171184"),
            ("editor.lineHighlightBackground", "#0000000a"),
            ("editor.lineHighlightBorder", "#eeeeee"),
            ("editor.selectionBackground", "#add6ff"),
            ("editor.inactiveSelectionBackground", "#e5ebf1"),
            ("editor.selectionHighlightBackground", "#add6ff80"),
            ("editor.wordHighlightBackground", "#57575740"),
            ("editor.findMatchBackground", "#a8ac94"),
            ("editor.findMatchHighlightBackground", "#ea5c0055"),
            ("editorCursor.foreground", "#000000"),
            ("editorWhitespace.foreground", "#33333333"),
            ("editorIndentGuide.background1", "#d3d3d3"),
            ("editorIndentGuide.activeBackground1", "#939393"),
            ("editorRuler.foreground", "#d3d3d3"),
            ("editorBracketMatch.background", "#0064001a"),
            ("editorBracketMatch.border", "#b9b9b9"),
            ("editorBracketHighlight.foreground1", "#0431fa"),
            ("editorBracketHighlight.foreground2", "#319331"),
            ("editorBracketHighlight.foreground3", "#7b3814"),
            ("editorError.foreground", "#e51400"),
            ("editorWarning.foreground", "#bf8803"),
            ("editorInfo.foreground", "#1a85ff"),
            ("editorGutter.background", "#ffffff"),
            ("editorWidget.background", "#f8f8f8"),
            ("editorWidget.border", "#c8c8c8"),
            ("editorSuggestWidget.background", "#f8f8f8"),
            ("editorSuggestWidget.border", "#c8c8c8"),
            ("editorSuggestWidget.foreground", "#3b3b3b"),
            ("editorSuggestWidget.selectedBackground", "#e8e8e8"),
            ("editorSuggestWidget.highlightForeground", "#0066bf"),
            ("minimap.background", "#ffffff"),
            ("minimapSlider.background", "#64646433"),
            ("minimapSlider.hoverBackground", "#64646459"),
            ("scrollbarSlider.background", "#64646466"),
            ("scrollbarSlider.hoverBackground", "#646464b3"),
            ("scrollbarSlider.activeBackground", "#00000099"),
            ("activityBar.background", "#f8f8f8"),
            ("activityBar.foreground", "#1f1f1f"),
            ("activityBar.inactiveForeground", "#616161"),
            ("activityBar.activeBorder", "#005fb8"),
            ("activityBar.border", "#e5e5e5"),
            ("activityBarBadge.background", "#005fb8"),
            ("activityBarBadge.foreground", "#ffffff"),
            ("sideBar.background", "#f8f8f8"),
            ("sideBar.foreground", "#3b3b3b"),
            ("sideBar.border", "#e5e5e5"),
            ("sideBarTitle.foreground", "#3b3b3b"),
            ("sideBarSectionHeader.background", "#f8f8f8"),
            ("sideBarSectionHeader.foreground", "#3b3b3b"),
            ("sideBarSectionHeader.border", "#e5e5e5"),
            ("list.activeSelectionBackground", "#e8e8e8"),
            ("list.activeSelectionForeground", "#000000"),
            ("list.inactiveSelectionBackground", "#e4e6f1"),
            ("list.hoverBackground", "#f2f2f2"),
            ("list.focusOutline", "#005fb8"),
            ("list.highlightForeground", "#0066bf"),
            ("tree.indentGuidesStroke", "#a9a9a9"),
            ("editorGroupHeader.tabsBackground", "#f8f8f8"),
            ("editorGroupHeader.tabsBorder", "#e5e5e5"),
            ("tab.activeBackground", "#ffffff"),
            ("tab.inactiveBackground", "#f8f8f8"),
            ("tab.hoverBackground", "#ffffff"),
            ("tab.activeForeground", "#3b3b3b"),
            ("tab.inactiveForeground", "#868686"),
            ("tab.activeBorderTop", "#005fb8"),
            ("tab.border", "#e5e5e5"),
            ("tab.unfocusedActiveBorderTop", "#e5e5e5"),
            ("breadcrumb.foreground", "#616161"),
            ("breadcrumb.focusForeground", "#3b3b3b"),
            ("titleBar.activeBackground", "#f8f8f8"),
            ("titleBar.activeForeground", "#1e1e1e"),
            ("titleBar.inactiveBackground", "#f8f8f8"),
            ("titleBar.border", "#e5e5e5"),
            ("menu.background", "#ffffff"),
            ("menu.foreground", "#3b3b3b"),
            ("menu.selectionBackground", "#005fb8"),
            ("menu.selectionForeground", "#ffffff"),
            ("menu.separatorBackground", "#d4d4d4"),
            ("menu.border", "#cecece"),
            ("statusBar.background", "#f8f8f8"),
            ("statusBar.foreground", "#3b3b3b"),
            ("statusBar.border", "#e5e5e5"),
            ("statusBar.noFolderBackground", "#f8f8f8"),
            ("statusBarItem.hoverBackground", "#1f1f1f11"),
            ("statusBarItem.remoteBackground", "#005fb8"),
            ("statusBarItem.remoteForeground", "#ffffff"),
            ("panel.background", "#f8f8f8"),
            ("panel.border", "#e5e5e5"),
            ("panelTitle.activeForeground", "#3b3b3b"),
            ("panelTitle.inactiveForeground", "#3b3b3b99"),
            ("panelTitle.activeBorder", "#005fb8"),
            ("terminal.background", "#f8f8f8"),
            ("terminal.foreground", "#3b3b3b"),
            ("terminalCursor.foreground", "#005fb8"),
            ("terminal.selectionBackground", "#add6ff"),
            ("terminal.ansiBlack", "#000000"),
            ("terminal.ansiRed", "#cd3131"),
            ("terminal.ansiGreen", "#107c10"),
            ("terminal.ansiYellow", "#949800"),
            ("terminal.ansiBlue", "#0451a5"),
            ("terminal.ansiMagenta", "#bc05bc"),
            ("terminal.ansiCyan", "#0598bc"),
            ("terminal.ansiWhite", "#555555"),
            ("terminal.ansiBrightBlack", "#666666"),
            ("terminal.ansiBrightRed", "#cd3131"),
            ("terminal.ansiBrightGreen", "#14ce14"),
            ("terminal.ansiBrightYellow", "#b5ba00"),
            ("terminal.ansiBrightBlue", "#0451a5"),
            ("terminal.ansiBrightMagenta", "#bc05bc"),
            ("terminal.ansiBrightCyan", "#0598bc"),
            ("terminal.ansiBrightWhite", "#a5a5a5"),
            ("input.background", "#ffffff"),
            ("input.foreground", "#3b3b3b"),
            ("input.border", "#cecece"),
            ("input.placeholderForeground", "#767676"),
            ("inputOption.activeBackground", "#bed6ed"),
            ("inputOption.activeBorder", "#005fb8"),
            ("dropdown.background", "#ffffff"),
            ("dropdown.border", "#cecece"),
            ("checkbox.background", "#f8f8f8"),
            ("checkbox.border", "#cecece"),
            ("button.background", "#005fb8"),
            ("button.foreground", "#ffffff"),
            ("button.hoverBackground", "#0258a8"),
            ("button.secondaryBackground", "#e5e5e5"),
            ("button.secondaryForeground", "#3b3b3b"),
            ("quickInput.background", "#f8f8f8"),
            ("quickInput.foreground", "#3b3b3b"),
            ("quickInputList.focusBackground", "#e8e8e8"),
            ("badge.background", "#cccccc"),
            ("badge.foreground", "#3b3b3b"),
            ("settings.modifiedItemIndicator", "#005fb8"),
            ("settings.headerForeground", "#1f1f1f"),
            ("sash.hoverBorder", "#005fb8"),
            ("welcomePage.tileBackground", "#f3f3f3"),
        ]
    }
}

fn base_tokens(dark: bool) -> Vec<(Tok, &'static str, bool)> {
    if dark {
        vec![
            (Tok::Text, "#cccccc", false),
            (Tok::Keyword, "#569cd6", false),
            (Tok::Type, "#4ec9b0", false),
            (Tok::Function, "#dcdcaa", false),
            (Tok::String, "#ce9178", false),
            (Tok::Number, "#b5cea8", false),
            (Tok::Comment, "#6a9955", false),
            (Tok::Annotation, "#dcdcaa", false),
            (Tok::Operator, "#d4d4d4", false),
            (Tok::Punct, "#cccccc", false),
            (Tok::Constant, "#569cd6", false),
            (Tok::Variable, "#9cdcfe", false),
            (Tok::Property, "#9cdcfe", false),
            (Tok::Tag, "#569cd6", false),
            (Tok::Attribute, "#9cdcfe", false),
            (Tok::Heading, "#569cd6", false),
            (Tok::Escape, "#d7ba7d", false),
        ]
    } else {
        vec![
            (Tok::Text, "#3b3b3b", false),
            (Tok::Keyword, "#0000ff", false),
            (Tok::Type, "#267f99", false),
            (Tok::Function, "#795e26", false),
            (Tok::String, "#a31515", false),
            (Tok::Number, "#098658", false),
            (Tok::Comment, "#008000", false),
            (Tok::Annotation, "#795e26", false),
            (Tok::Operator, "#000000", false),
            (Tok::Punct, "#3b3b3b", false),
            (Tok::Constant, "#0000ff", false),
            (Tok::Variable, "#001080", false),
            (Tok::Property, "#001080", false),
            (Tok::Tag, "#800000", false),
            (Tok::Attribute, "#e50000", false),
            (Tok::Heading, "#800000", false),
            (Tok::Escape, "#ee0000", false),
        ]
    }
}

const BUILTIN: &[&str] = &[
    include_str!("../assets/themes/midnight-blue.json"),
    include_str!("../assets/themes/midnight-blue-light.json"),
    include_str!("../assets/themes/deep-ocean.json"),
    include_str!("../assets/themes/dark-modern.json"),
    include_str!("../assets/themes/light-modern.json"),
    include_str!("../assets/themes/monokai.json"),
    include_str!("../assets/themes/solarized-dark.json"),
    include_str!("../assets/themes/high-contrast.json"),
    include_str!("../assets/themes/espresso.json"),
    include_str!("../assets/themes/glacier.json"),
    include_str!("../assets/themes/deep-sea-coral.json"),
    include_str!("../assets/themes/forest-cabin.json"),
    include_str!("../assets/themes/graphite.json"),
    include_str!("../assets/themes/neon-arcade.json"),
    include_str!("../assets/themes/terminal-green.json"),
    include_str!("../assets/themes/sakura.json"),
    include_str!("../assets/themes/sand-dune.json"),
    include_str!("../assets/themes/lavender-mist.json"),
];

pub fn builtin_source(name: &str) -> Option<&'static str> {
    BUILTIN.iter().copied().find(|src| {
        jsonc::parse(src).ok().and_then(|v| v.get("name").and_then(|n| n.as_str()).map(|n| n == name)).unwrap_or(false)
    })
}

impl Theme {
    pub fn from_json(src: &str, fallback_name: &str) -> Result<Theme, String> {
        let v = jsonc::parse(src)?;
        let obj = v.as_object().ok_or("theme root must be an object")?;
        let name = obj.get("name").and_then(Value::as_str).unwrap_or(fallback_name).to_string();
        let ty = obj.get("type").and_then(Value::as_str).unwrap_or("dark");
        let dark = !(ty == "light" || ty == "hcLight");
        let mut t = Theme { name, dark, file: None, colors: HashMap::new(), tokens: HashMap::new() };
        for (k, v) in base_colors(dark) {
            if let Some(c) = parse_color(v) {
                t.colors.insert(k.to_string(), c);
            }
        }
        if let Some(Value::Object(colors)) = obj.get("colors") {
            for (k, v) in colors {
                if let Some(c) = v.as_str().and_then(parse_color) {
                    t.colors.insert(k.clone(), c);
                }
            }
        }
        let fg = t.c("editor.foreground");
        for (tok, c, italic) in base_tokens(dark) {
            t.tokens.insert(tok, TokStyle { color: parse_color(c).unwrap_or(fg), italic, bold: false });
        }
        t.tokens.insert(Tok::Text, TokStyle { color: fg, italic: false, bold: false });
        t.tokens.insert(Tok::Punct, TokStyle { color: fg, italic: false, bold: false });
        if let Some(Value::Array(rules)) = obj.get("tokenColors") {
            t.apply_token_rules(rules);
        }
        // Our own simple token map: "tokens": { "keyword": "#..", "comment": { "foreground": "#..", "fontStyle": "italic" } }
        if let Some(Value::Object(m)) = obj.get("tokens") {
            t.apply_token_map(m);
        }
        Ok(t)
    }

    fn apply_token_rules(&mut self, rules: &[Value]) {
        // Parse rules into (selector, style).
        let mut parsed: Vec<(String, Option<Color32>, Option<String>)> = Vec::new();
        for r in rules {
            let settings = match r.get("settings") {
                Some(s) => s,
                None => continue,
            };
            let color = settings.get("foreground").and_then(Value::as_str).and_then(parse_color);
            let style = settings.get("fontStyle").and_then(Value::as_str).map(str::to_string);
            let scopes: Vec<String> = match r.get("scope") {
                Some(Value::String(s)) => s.split(',').map(|x| x.trim().to_string()).collect(),
                Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(|x| x.trim().to_string()).collect(),
                _ => {
                    // global settings (old tmTheme style)
                    if let Some(c) = color {
                        self.colors.entry("editor.foreground".into()).or_insert(c);
                    }
                    continue;
                }
            };
            for s in scopes {
                // descendant selectors: use the last segment
                let last = s.split_whitespace().last().unwrap_or("").to_string();
                if !last.is_empty() {
                    parsed.push((last, color, style.clone()));
                }
            }
        }
        for &tok in TOKS {
            let mut found: Option<(Option<Color32>, Option<String>)> = None;
            'reps: for rep in tok.scopes() {
                let mut best_len = 0usize;
                for (sel, color, style) in &parsed {
                    let matches = rep == sel || rep.starts_with(&format!("{sel}."));
                    if matches && sel.len() >= best_len {
                        best_len = sel.len();
                        found = Some((*color, style.clone()));
                    }
                }
                if found.is_some() {
                    break 'reps;
                }
            }
            if let Some((color, style)) = found {
                let e = self.tokens.entry(tok).or_insert(TokStyle { color: Color32::GRAY, italic: false, bold: false });
                if let Some(c) = color {
                    e.color = c;
                }
                if let Some(st) = style {
                    e.italic = st.contains("italic");
                    e.bold = st.contains("bold");
                }
            }
        }
    }

    pub fn apply_token_map(&mut self, m: &Map<String, Value>) {
        for &tok in TOKS {
            if let Some(v) = m.get(tok.key()) {
                let e = self.tokens.entry(tok).or_insert(TokStyle { color: Color32::GRAY, italic: false, bold: false });
                match v {
                    Value::String(s) => {
                        if let Some(c) = parse_color(s) {
                            e.color = c;
                        }
                    }
                    Value::Object(o) => {
                        if let Some(c) = o.get("foreground").and_then(Value::as_str).and_then(parse_color) {
                            e.color = c;
                        }
                        if let Some(st) = o.get("fontStyle").and_then(Value::as_str) {
                            e.italic = st.contains("italic");
                            e.bold = st.contains("bold");
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    pub fn apply_color_customizations(&mut self, m: &Map<String, Value>) {
        for (k, v) in m {
            // VS Code allows "[Theme Name]": { ... } scoped customizations.
            if k.starts_with('[') {
                if k.trim_matches(|c| c == '[' || c == ']') == self.name {
                    if let Value::Object(inner) = v {
                        self.apply_color_customizations(inner);
                    }
                }
                continue;
            }
            if let Some(c) = v.as_str().and_then(parse_color) {
                self.colors.insert(k.clone(), c);
            }
        }
    }

    /// Theme color with sensible fallbacks.
    pub fn c(&self, key: &str) -> Color32 {
        if let Some(c) = self.colors.get(key) {
            return *c;
        }
        // Derived fallbacks
        let fb = match key {
            "editorGutter.background" | "minimap.background" => "editor.background",
            "terminal.background" => "panel.background",
            "terminal.foreground" => "foreground",
            "editorSuggestWidget.background" | "quickInput.background" => "editorWidget.background",
            "menu.background" => "editorWidget.background",
            "menu.foreground" | "sideBar.foreground" | "editor.foreground" | "icon.foreground" | "notifications.foreground" => "foreground",
            "breadcrumb.background" => "editor.background",
            "editorWatermark.foreground" | "titleBar.inactiveForeground" => "descriptionForeground",
            "keybindingLabel.background" | "toolbar.hoverBackground" => "list.hoverBackground",
            "list.errorForeground" => "editorError.foreground",
            "notifications.background" => "editorWidget.background",
            "notifications.border" | "widget.border" | "welcomePage.tileBorder" => "editorWidget.border",
            _ => "",
        };
        if !fb.is_empty() {
            if let Some(c) = self.colors.get(fb) {
                return *c;
            }
        }
        if self.dark { Color32::from_gray(200) } else { Color32::from_gray(50) }
    }

    pub fn has(&self, key: &str) -> bool {
        self.colors.contains_key(key)
    }

    pub fn tok(&self, t: Tok) -> TokStyle {
        match t {
            Tok::Bracket1 => TokStyle { color: self.c("editorBracketHighlight.foreground1"), italic: false, bold: false },
            Tok::Bracket2 => TokStyle { color: self.c("editorBracketHighlight.foreground2"), italic: false, bold: false },
            Tok::Bracket3 => TokStyle { color: self.c("editorBracketHighlight.foreground3"), italic: false, bold: false },
            _ => self.tokens.get(&t).copied().unwrap_or(TokStyle { color: self.c("editor.foreground"), italic: false, bold: false }),
        }
    }

    pub fn ansi(&self, idx: u8) -> Color32 {
        const NAMES: [&str; 16] = [
            "terminal.ansiBlack", "terminal.ansiRed", "terminal.ansiGreen", "terminal.ansiYellow", "terminal.ansiBlue",
            "terminal.ansiMagenta", "terminal.ansiCyan", "terminal.ansiWhite", "terminal.ansiBrightBlack",
            "terminal.ansiBrightRed", "terminal.ansiBrightGreen", "terminal.ansiBrightYellow", "terminal.ansiBrightBlue",
            "terminal.ansiBrightMagenta", "terminal.ansiBrightCyan", "terminal.ansiBrightWhite",
        ];
        if idx < 16 {
            return self.c(NAMES[idx as usize]);
        }
        if idx < 232 {
            let i = idx - 16;
            let v = |n: u8| if n == 0 { 0 } else { 55 + n * 40 };
            return Color32::from_rgb(v(i / 36), v((i / 6) % 6), v(i % 6));
        }
        let g = 8 + (idx - 232) * 10;
        Color32::from_rgb(g, g, g)
    }

    /// Export as a VS Code compatible theme file (used by "Create Theme From Current").
    pub fn to_json(&self, new_name: &str) -> String {
        let mut colors = Map::new();
        let mut keys: Vec<_> = self.colors.keys().cloned().collect();
        keys.sort();
        for k in keys {
            colors.insert(k.clone(), Value::String(color_hex(self.colors[&k])));
        }
        let mut tokens = Map::new();
        for &t in TOKS {
            if matches!(t, Tok::Bracket1 | Tok::Bracket2 | Tok::Bracket3) {
                continue;
            }
            let s = self.tok(t);
            let mut o = Map::new();
            o.insert("foreground".into(), Value::String(color_hex(s.color)));
            let mut fs = Vec::new();
            if s.italic {
                fs.push("italic");
            }
            if s.bold {
                fs.push("bold");
            }
            if !fs.is_empty() {
                o.insert("fontStyle".into(), Value::String(fs.join(" ")));
            }
            tokens.insert(t.key().into(), Value::Object(o));
        }
        let mut root = Map::new();
        root.insert("name".into(), Value::String(new_name.into()));
        root.insert("type".into(), Value::String(if self.dark { "dark" } else { "light" }.into()));
        root.insert("colors".into(), Value::Object(colors));
        root.insert("tokens".into(), Value::Object(tokens));
        serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default()
    }
}

/// All available themes: built-ins plus every *.json in the themes folder.
pub fn load_all() -> (Vec<Theme>, Vec<String>) {
    let mut themes = Vec::new();
    let mut errors = Vec::new();
    for src in BUILTIN {
        match Theme::from_json(src, "Builtin") {
            Ok(t) => themes.push(t),
            Err(e) => errors.push(format!("builtin theme: {e}")),
        }
    }
    if let Ok(rd) = std::fs::read_dir(paths::themes()) {
        let mut files: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        files.sort();
        for p in files {
            if p.extension().map(|e| e.eq_ignore_ascii_case("json")).unwrap_or(false) {
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|s| Theme::from_json(&s, &stem)) {
                    Ok(mut t) => {
                        t.file = Some(p.clone());
                        themes.retain(|o| o.name != t.name);
                        themes.push(t);
                    }
                    Err(e) => errors.push(format!("{}: {e}", p.display())),
                }
            }
        }
    }
    (themes, errors)
}

/// Apply the theme to egui's widgets so menus, inputs, scrollbars etc. match.
pub fn apply_to_egui(ctx: &egui::Context, t: &Theme, ui_font: f32) {
    use egui::{style::Selection, CornerRadius, Stroke, Visuals};
    let mut v = if t.dark { Visuals::dark() } else { Visuals::light() };
    let fg = t.c("foreground");
    v.override_text_color = Some(fg);
    v.panel_fill = t.c("sideBar.background");
    v.window_fill = t.c("menu.background");
    v.window_stroke = Stroke::new(1.0, t.c("menu.border"));
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = CornerRadius::same(5);
    v.extreme_bg_color = t.c("input.background");
    v.faint_bg_color = t.c("list.hoverBackground");
    v.code_bg_color = t.c("editor.background");
    v.hyperlink_color = t.c("textLink.foreground");
    v.error_fg_color = t.c("errorForeground");
    v.warn_fg_color = t.c("editorWarning.foreground");
    v.selection = Selection { bg_fill: t.c("editor.selectionBackground"), stroke: Stroke::new(1.0, fg) };
    v.text_cursor.stroke = Stroke::new(2.0, t.c("editorCursor.foreground"));
    v.window_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color: t.c("widget.shadow") };
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 3], blur: 10, spread: 0, color: t.c("widget.shadow") };
    v.striped = false;
    v.slider_trailing_fill = true;
    let r = CornerRadius::same(3);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = t.c("sideBar.background");
    w.noninteractive.weak_bg_fill = t.c("sideBar.background");
    w.noninteractive.bg_stroke = Stroke::new(1.0, t.c("menu.separatorBackground"));
    w.noninteractive.fg_stroke = Stroke::new(1.0, fg);
    w.noninteractive.corner_radius = r;
    w.inactive.bg_fill = t.c("button.secondaryBackground");
    w.inactive.weak_bg_fill = t.c("button.secondaryBackground");
    w.inactive.bg_stroke = Stroke::new(1.0, t.c("input.border"));
    w.inactive.fg_stroke = Stroke::new(1.0, fg);
    w.inactive.corner_radius = r;
    w.hovered.bg_fill = t.c("list.hoverBackground");
    w.hovered.weak_bg_fill = t.c("list.hoverBackground");
    w.hovered.bg_stroke = Stroke::new(1.0, t.c("focusBorder"));
    w.hovered.fg_stroke = Stroke::new(1.0, fg);
    w.hovered.corner_radius = r;
    w.hovered.expansion = 0.0;
    w.active.bg_fill = t.c("list.activeSelectionBackground");
    w.active.weak_bg_fill = t.c("list.activeSelectionBackground");
    w.active.bg_stroke = Stroke::new(1.0, t.c("focusBorder"));
    w.active.fg_stroke = Stroke::new(1.0, t.c("list.activeSelectionForeground"));
    w.active.corner_radius = r;
    w.active.expansion = 0.0;
    w.open.bg_fill = t.c("list.inactiveSelectionBackground");
    w.open.weak_bg_fill = t.c("list.inactiveSelectionBackground");
    w.open.fg_stroke = Stroke::new(1.0, fg);
    w.open.corner_radius = r;
    ctx.set_visuals(v);

    ctx.style_mut(|s| {
        use egui::{FontFamily, FontId, TextStyle};
        s.text_styles = [
            (TextStyle::Small, FontId::new(ui_font - 2.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(ui_font, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(ui_font, FontFamily::Proportional)),
            (TextStyle::Heading, FontId::new(ui_font + 8.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(ui_font, FontFamily::Monospace)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
        s.spacing.menu_margin = egui::Margin::same(5);
        s.spacing.interact_size.y = ui_font + 9.0;
        s.spacing.scroll = egui::style::ScrollStyle {
            floating: true,
            bar_width: 10.0,
            floating_width: 10.0,
            floating_allocated_width: 0.0,
            handle_min_length: 20.0,
            bar_inner_margin: 0.0,
            bar_outer_margin: 0.0,
            dormant_background_opacity: 0.0,
            active_background_opacity: 0.0,
            interact_background_opacity: 0.0,
            dormant_handle_opacity: 0.0,
            active_handle_opacity: 0.6,
            interact_handle_opacity: 1.0,
            foreground_color: false,
            ..Default::default()
        };
        s.interaction.selectable_labels = false;
        s.interaction.tooltip_delay = 0.6;
    });
}
