//! Lightweight, theme-driven syntax highlighting for many languages (Java first).
//! A single fast scanner configured per language — no regex, no grammar files.

use crate::theme::Tok;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Code,
    Markup,
    Markdown,
    Json,
    Css,
    Yaml,
    Ini,
    Plain,
}

pub struct Lang {
    pub id: &'static str,
    pub name: &'static str,
    pub exts: &'static [&'static str],
    pub files: &'static [&'static str],
    pub mode: Mode,
    pub line_comments: &'static [&'static str],
    pub block_comment: Option<(&'static str, &'static str)>,
    pub keywords: &'static [&'static str],
    pub types: &'static [&'static str],
    pub constants: &'static [&'static str],
    pub quotes: &'static str,
    pub triple_quotes: bool,
    pub caps_are_types: bool,
    pub annotation_char: Option<char>,
    pub var_prefix: Option<char>,
    pub preprocessor: bool,
    pub case_insensitive: bool,
    pub c_like_braces: bool,
}

const fn lang(id: &'static str, name: &'static str, exts: &'static [&'static str]) -> Lang {
    Lang {
        id,
        name,
        exts,
        files: &[],
        mode: Mode::Code,
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        keywords: &[],
        types: &[],
        constants: &["true", "false", "null"],
        quotes: "\"'",
        triple_quotes: false,
        caps_are_types: true,
        annotation_char: None,
        var_prefix: None,
        preprocessor: false,
        case_insensitive: false,
        c_like_braces: true,
    }
}

const JAVA_KW: &[&str] = &[
    "abstract", "assert", "break", "case", "catch", "class", "const", "continue", "default", "do", "else", "enum",
    "extends", "final", "finally", "for", "goto", "if", "implements", "import", "instanceof", "interface", "native",
    "new", "package", "private", "protected", "public", "return", "static", "strictfp", "super", "switch",
    "synchronized", "this", "throw", "throws", "transient", "try", "volatile", "while", "var", "record", "yield",
    "sealed", "permits", "non-sealed", "module", "requires", "exports", "opens", "uses", "provides", "with", "to",
    "open", "transitive", "when",
];
const JAVA_TYPES: &[&str] = &["boolean", "byte", "char", "double", "float", "int", "long", "short", "void"];

pub static LANGS: &[Lang] = &[
    Lang { keywords: JAVA_KW, types: JAVA_TYPES, annotation_char: Some('@'), triple_quotes: true, ..lang("java", "Java", &["java", "jav"]) },
    Lang {
        keywords: &["package", "import", "class", "interface", "fun", "val", "var", "object", "companion", "if", "else", "when", "for", "while", "do", "return", "break", "continue", "throw", "try", "catch", "finally", "is", "in", "as", "this", "super", "typealias", "constructor", "init", "private", "public", "protected", "internal", "open", "override", "abstract", "final", "sealed", "data", "enum", "annotation", "inline", "suspend", "lateinit", "operator", "infix", "out", "reified", "by", "where", "const", "vararg"],
        types: &["Int", "Long", "Double", "Float", "Boolean", "Char", "String", "Unit", "Any", "Nothing", "Byte", "Short"],
        annotation_char: Some('@'),
        triple_quotes: true,
        ..lang("kotlin", "Kotlin", &["kt", "kts"])
    },
    Lang {
        keywords: &["auto", "break", "case", "const", "continue", "default", "do", "else", "enum", "extern", "for", "goto", "if", "inline", "register", "restrict", "return", "sizeof", "static", "struct", "switch", "typedef", "union", "volatile", "while"],
        types: &["char", "double", "float", "int", "long", "short", "signed", "unsigned", "void", "size_t", "bool", "uint8_t", "uint16_t", "uint32_t", "uint64_t", "int8_t", "int16_t", "int32_t", "int64_t"],
        constants: &["NULL", "true", "false"],
        preprocessor: true,
        caps_are_types: false,
        ..lang("c", "C", &["c", "h"])
    },
    Lang {
        keywords: &["alignas", "alignof", "auto", "break", "case", "catch", "class", "const", "constexpr", "const_cast", "continue", "decltype", "default", "delete", "do", "dynamic_cast", "else", "enum", "explicit", "export", "extern", "for", "friend", "goto", "if", "inline", "mutable", "namespace", "new", "noexcept", "operator", "private", "protected", "public", "register", "reinterpret_cast", "return", "sizeof", "static", "static_assert", "static_cast", "struct", "switch", "template", "this", "throw", "try", "typedef", "typeid", "typename", "union", "using", "virtual", "volatile", "while", "override", "final", "co_await", "co_return", "co_yield", "concept", "requires"],
        types: &["bool", "char", "char8_t", "char16_t", "char32_t", "double", "float", "int", "long", "short", "signed", "unsigned", "void", "wchar_t", "size_t", "string", "vector", "map", "std"],
        constants: &["nullptr", "true", "false", "NULL"],
        preprocessor: true,
        caps_are_types: false,
        ..lang("cpp", "C++", &["cpp", "cc", "cxx", "hpp", "hh", "hxx", "ino"])
    },
    Lang {
        keywords: &["abstract", "as", "base", "break", "case", "catch", "checked", "class", "const", "continue", "default", "delegate", "do", "else", "enum", "event", "explicit", "extern", "finally", "fixed", "for", "foreach", "goto", "if", "implicit", "in", "interface", "internal", "is", "lock", "namespace", "new", "operator", "out", "override", "params", "private", "protected", "public", "readonly", "ref", "return", "sealed", "sizeof", "stackalloc", "static", "struct", "switch", "this", "throw", "try", "typeof", "unchecked", "unsafe", "using", "virtual", "volatile", "while", "async", "await", "var", "get", "set", "init", "record", "yield", "where", "partial"],
        types: &["bool", "byte", "char", "decimal", "double", "float", "int", "long", "object", "sbyte", "short", "string", "uint", "ulong", "ushort", "void", "dynamic"],
        preprocessor: true,
        ..lang("csharp", "C#", &["cs", "csx"])
    },
    Lang {
        keywords: &["async", "await", "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do", "else", "export", "extends", "finally", "for", "from", "function", "if", "import", "in", "instanceof", "let", "new", "of", "return", "static", "super", "switch", "this", "throw", "try", "typeof", "var", "void", "while", "with", "yield", "get", "set"],
        constants: &["true", "false", "null", "undefined", "NaN", "Infinity"],
        quotes: "\"'`",
        caps_are_types: true,
        ..lang("javascript", "JavaScript", &["js", "mjs", "cjs", "jsx"])
    },
    Lang {
        keywords: &["abstract", "as", "async", "await", "break", "case", "catch", "class", "const", "continue", "declare", "default", "delete", "do", "else", "enum", "export", "extends", "finally", "for", "from", "function", "if", "implements", "import", "in", "instanceof", "interface", "is", "keyof", "let", "module", "namespace", "new", "of", "private", "protected", "public", "readonly", "return", "static", "super", "switch", "this", "throw", "try", "type", "typeof", "var", "while", "yield", "satisfies"],
        types: &["any", "boolean", "number", "string", "symbol", "unknown", "never", "void", "object", "bigint"],
        constants: &["true", "false", "null", "undefined"],
        quotes: "\"'`",
        annotation_char: Some('@'),
        ..lang("typescript", "TypeScript", &["ts", "tsx", "mts", "cts"])
    },
    Lang {
        keywords: &["as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "type", "unsafe", "use", "where", "while", "macro_rules"],
        types: &["bool", "char", "f32", "f64", "i8", "i16", "i32", "i64", "i128", "isize", "str", "u8", "u16", "u32", "u64", "u128", "usize", "String", "Vec", "Option", "Result", "Box"],
        constants: &["true", "false", "None", "Some", "Ok", "Err"],
        quotes: "\"",
        annotation_char: Some('#'),
        ..lang("rust", "Rust", &["rs"])
    },
    Lang {
        keywords: &["break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough", "for", "func", "go", "goto", "if", "import", "interface", "map", "package", "range", "return", "select", "struct", "switch", "type", "var"],
        types: &["bool", "byte", "complex64", "complex128", "error", "float32", "float64", "int", "int8", "int16", "int32", "int64", "rune", "string", "uint", "uint8", "uint16", "uint32", "uint64", "uintptr", "any"],
        constants: &["true", "false", "nil", "iota"],
        quotes: "\"'`",
        caps_are_types: false,
        ..lang("go", "Go", &["go"])
    },
    Lang {
        keywords: &["and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield", "match", "case", "self", "print"],
        types: &["int", "float", "str", "bool", "list", "dict", "set", "tuple", "bytes", "object"],
        constants: &["True", "False", "None"],
        line_comments: &["#"],
        block_comment: None,
        triple_quotes: true,
        annotation_char: Some('@'),
        c_like_braces: false,
        ..lang("python", "Python", &["py", "pyw", "pyi"])
    },
    Lang {
        keywords: &["alias", "and", "begin", "break", "case", "class", "def", "defined?", "do", "else", "elsif", "end", "ensure", "for", "if", "in", "module", "next", "not", "or", "redo", "rescue", "retry", "return", "self", "super", "then", "undef", "unless", "until", "when", "while", "yield", "require", "puts"],
        constants: &["true", "false", "nil"],
        line_comments: &["#"],
        block_comment: None,
        var_prefix: Some('@'),
        c_like_braces: false,
        ..lang("ruby", "Ruby", &["rb", "rake", "gemspec"])
    },
    Lang {
        keywords: &["abstract", "and", "as", "break", "case", "catch", "class", "clone", "const", "continue", "declare", "default", "do", "echo", "else", "elseif", "empty", "enddeclare", "endfor", "endforeach", "endif", "endswitch", "endwhile", "extends", "final", "finally", "fn", "for", "foreach", "function", "global", "if", "implements", "include", "include_once", "instanceof", "interface", "isset", "list", "match", "namespace", "new", "or", "print", "private", "protected", "public", "readonly", "require", "require_once", "return", "static", "switch", "throw", "trait", "try", "unset", "use", "var", "while", "xor", "yield"],
        line_comments: &["//", "#"],
        var_prefix: Some('$'),
        case_insensitive: true,
        ..lang("php", "PHP", &["php", "phtml"])
    },
    Lang {
        keywords: &["and", "break", "do", "else", "elseif", "end", "for", "function", "goto", "if", "in", "local", "not", "or", "repeat", "return", "then", "until", "while"],
        constants: &["true", "false", "nil"],
        line_comments: &["--"],
        block_comment: Some(("--[[", "]]")),
        caps_are_types: false,
        c_like_braces: false,
        ..lang("lua", "Lua", &["lua"])
    },
    Lang {
        keywords: &["if", "then", "else", "elif", "fi", "case", "esac", "for", "while", "until", "do", "done", "in", "function", "return", "break", "continue", "local", "export", "readonly", "declare", "source", "echo", "exit", "set", "unset", "shift", "cd", "test"],
        constants: &["true", "false"],
        line_comments: &["#"],
        block_comment: None,
        var_prefix: Some('$'),
        caps_are_types: false,
        c_like_braces: false,
        ..lang("shell", "Shell Script", &["sh", "bash", "zsh", "ksh"])
    },
    Lang {
        keywords: &["begin", "break", "catch", "class", "continue", "data", "define", "do", "dynamicparam", "else", "elseif", "end", "exit", "filter", "finally", "for", "foreach", "from", "function", "if", "in", "param", "process", "return", "switch", "throw", "trap", "try", "until", "using", "var", "while", "workflow", "-eq", "-ne", "-gt", "-lt", "-ge", "-le", "-like", "-notlike", "-match", "-and", "-or", "-not"],
        constants: &["$true", "$false", "$null"],
        line_comments: &["#"],
        block_comment: Some(("<#", "#>")),
        var_prefix: Some('$'),
        case_insensitive: true,
        caps_are_types: false,
        ..lang("powershell", "PowerShell", &["ps1", "psm1", "psd1"])
    },
    Lang {
        keywords: &["echo", "set", "if", "else", "for", "in", "do", "goto", "call", "exit", "not", "exist", "defined", "errorlevel", "setlocal", "endlocal", "enabledelayedexpansion", "pause", "rem", "start", "shift", "cd", "pushd", "popd", "equ", "neq", "lss", "leq", "gtr", "geq", "off", "on"],
        constants: &[],
        line_comments: &["::", "REM ", "rem "],
        block_comment: None,
        var_prefix: Some('%'),
        case_insensitive: true,
        caps_are_types: false,
        quotes: "\"",
        c_like_braces: false,
        ..lang("bat", "Batch", &["bat", "cmd"])
    },
    Lang {
        keywords: &["select", "from", "where", "insert", "into", "values", "update", "set", "delete", "create", "table", "drop", "alter", "add", "column", "index", "view", "join", "inner", "left", "right", "outer", "full", "on", "group", "by", "order", "having", "limit", "offset", "as", "and", "or", "not", "in", "is", "like", "between", "union", "all", "distinct", "case", "when", "then", "else", "end", "primary", "key", "foreign", "references", "default", "unique", "constraint", "exists", "if", "begin", "commit", "rollback", "transaction", "asc", "desc", "with", "returning"],
        types: &["int", "integer", "bigint", "smallint", "varchar", "char", "text", "date", "datetime", "timestamp", "boolean", "bool", "float", "double", "decimal", "numeric", "real", "blob", "serial", "uuid", "json"],
        constants: &["null", "true", "false"],
        line_comments: &["--"],
        case_insensitive: true,
        caps_are_types: false,
        ..lang("sql", "SQL", &["sql"])
    },
    Lang {
        keywords: &["abstract", "case", "catch", "class", "def", "do", "else", "extends", "final", "finally", "for", "forSome", "if", "implicit", "import", "lazy", "match", "new", "object", "override", "package", "private", "protected", "return", "sealed", "super", "this", "throw", "trait", "try", "type", "val", "var", "while", "with", "yield", "given", "using", "enum", "then"],
        annotation_char: Some('@'),
        triple_quotes: true,
        ..lang("scala", "Scala", &["scala", "sc"])
    },
    Lang {
        keywords: &["as", "assert", "break", "case", "catch", "class", "const", "continue", "def", "default", "do", "else", "enum", "extends", "final", "finally", "for", "goto", "if", "implements", "import", "in", "instanceof", "interface", "new", "package", "private", "protected", "public", "return", "static", "super", "switch", "this", "throw", "throws", "trait", "try", "var", "while", "apply", "plugins", "dependencies", "repositories", "implementation", "testImplementation"],
        types: JAVA_TYPES,
        annotation_char: Some('@'),
        triple_quotes: true,
        ..lang("groovy", "Groovy", &["groovy", "gradle", "gvy"])
    },
    Lang {
        keywords: &["associatedtype", "class", "deinit", "enum", "extension", "fileprivate", "func", "import", "init", "inout", "internal", "let", "open", "operator", "private", "protocol", "public", "rethrows", "static", "struct", "subscript", "typealias", "var", "break", "case", "continue", "default", "defer", "do", "else", "fallthrough", "for", "guard", "if", "in", "repeat", "return", "switch", "where", "while", "as", "catch", "is", "super", "self", "Self", "throw", "throws", "try", "async", "await"],
        constants: &["true", "false", "nil"],
        annotation_char: Some('@'),
        triple_quotes: true,
        ..lang("swift", "Swift", &["swift"])
    },
    Lang {
        keywords: &["abstract", "as", "assert", "async", "await", "break", "case", "catch", "class", "const", "continue", "covariant", "default", "deferred", "do", "dynamic", "else", "enum", "export", "extends", "extension", "external", "factory", "final", "finally", "for", "get", "if", "implements", "import", "in", "interface", "is", "late", "library", "mixin", "new", "on", "operator", "part", "required", "rethrow", "return", "set", "show", "static", "super", "switch", "sync", "this", "throw", "try", "typedef", "var", "while", "with", "yield"],
        types: &["int", "double", "num", "bool", "void", "dynamic", "String", "List", "Map", "Set"],
        annotation_char: Some('@'),
        triple_quotes: true,
        ..lang("dart", "Dart", &["dart"])
    },
    Lang { mode: Mode::Json, line_comments: &["//"], quotes: "\"", ..lang("json", "JSON", &["json", "jsonc", "code-workspace", "babelrc", "eslintrc"]) },
    Lang { mode: Mode::Markup, line_comments: &[], block_comment: Some(("<!--", "-->")), ..lang("xml", "XML", &["xml", "xsd", "xsl", "xslt", "svg", "fxml", "iml", "pom", "plist", "csproj", "props", "xaml"]) },
    Lang { mode: Mode::Markup, line_comments: &[], block_comment: Some(("<!--", "-->")), ..lang("html", "HTML", &["html", "htm", "xhtml", "vue", "svelte"]) },
    Lang { mode: Mode::Css, line_comments: &["//"], ..lang("css", "CSS", &["css", "scss", "less", "sass"]) },
    Lang { mode: Mode::Markdown, line_comments: &[], block_comment: None, ..lang("markdown", "Markdown", &["md", "markdown", "mdx"]) },
    Lang { mode: Mode::Yaml, line_comments: &["#"], block_comment: None, constants: &["true", "false", "null", "yes", "no", "on", "off", "~"], ..lang("yaml", "YAML", &["yml", "yaml"]) },
    Lang { mode: Mode::Ini, line_comments: &["#"], block_comment: None, ..lang("toml", "TOML", &["toml", "lock"]) },
    Lang {
        mode: Mode::Ini,
        line_comments: &["#", ";", "!"],
        block_comment: None,
        files: &[".gitignore", ".gitattributes", ".editorconfig", ".env", ".npmrc", ".dockerignore"],
        ..lang("ini", "Properties", &["ini", "properties", "cfg", "conf", "env", "gitignore", "editorconfig"])
    },
    Lang {
        keywords: &["FROM", "RUN", "CMD", "LABEL", "EXPOSE", "ENV", "ADD", "COPY", "ENTRYPOINT", "VOLUME", "USER", "WORKDIR", "ARG", "ONBUILD", "STOPSIGNAL", "HEALTHCHECK", "SHELL", "AS"],
        line_comments: &["#"],
        block_comment: None,
        var_prefix: Some('$'),
        caps_are_types: false,
        files: &["Dockerfile", "dockerfile", "Containerfile"],
        c_like_braces: false,
        ..lang("dockerfile", "Dockerfile", &["dockerfile"])
    },
    Lang {
        keywords: &["ifeq", "ifneq", "ifdef", "ifndef", "else", "endif", "include", "define", "endef", "export", "override", ".PHONY"],
        line_comments: &["#"],
        block_comment: None,
        var_prefix: Some('$'),
        caps_are_types: false,
        files: &["Makefile", "makefile", "GNUmakefile"],
        c_like_braces: false,
        ..lang("makefile", "Makefile", &["mk", "mak"])
    },
    Lang {
        mode: Mode::Plain,
        line_comments: &[],
        block_comment: None,
        constants: &[],
        caps_are_types: false,
        c_like_braces: false,
        ..lang("plaintext", "Plain Text", &["txt", "log", "text"])
    },
];

pub fn plain() -> &'static Lang {
    LANGS.iter().find(|l| l.id == "plaintext").unwrap()
}

pub fn by_id(id: &str) -> &'static Lang {
    LANGS.iter().find(|l| l.id == id).unwrap_or_else(plain)
}

pub fn detect(path: &std::path::Path) -> &'static Lang {
    let file = path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    if let Some(l) = LANGS.iter().find(|l| l.files.iter().any(|f| f.eq_ignore_ascii_case(&file))) {
        return l;
    }
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    LANGS.iter().find(|l| l.exts.iter().any(|e| *e == ext)).unwrap_or_else(plain)
}

/// A highlighted span (byte range).
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub tok: Tok,
}

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c >= 0x80
}
fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

struct Scanner<'a> {
    s: &'a [u8],
    text: &'a str,
    i: usize,
    out: Vec<Span>,
    depth: i32,
    rainbow: bool,
}

impl<'a> Scanner<'a> {
    fn push(&mut self, start: usize, end: usize, tok: Tok) {
        if end > start {
            if let Some(last) = self.out.last_mut() {
                if last.tok == tok && last.end == start {
                    last.end = end;
                    return;
                }
            }
            self.out.push(Span { start, end, tok });
        }
    }
    fn starts(&self, pat: &str) -> bool {
        self.s[self.i..].starts_with(pat.as_bytes())
    }
    fn starts_ci(&self, pat: &str) -> bool {
        let p = pat.as_bytes();
        self.s.len() >= self.i + p.len() && self.s[self.i..self.i + p.len()].eq_ignore_ascii_case(p)
    }
    fn peek(&self, k: usize) -> u8 {
        *self.s.get(self.i + k).unwrap_or(&0)
    }
    fn to_eol(&mut self, tok: Tok) {
        let st = self.i;
        while self.i < self.s.len() && self.s[self.i] != b'\n' {
            self.i += 1;
        }
        self.push(st, self.i, tok);
    }
    fn until(&mut self, end: &str, tok: Tok) {
        let st = self.i;
        match self.text[self.i..].find(end) {
            Some(p) => self.i += p + end.len(),
            None => self.i = self.s.len(),
        }
        self.push(st, self.i, tok);
    }
    fn string(&mut self, q: u8, multiline: bool) {
        let st = self.i;
        self.i += 1;
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c == b'\\' {
                // escape sequence
                self.push(st.max(self.out.last().map(|l| l.end).unwrap_or(0)), self.i, Tok::String);
                let es = self.i;
                self.i = (self.i + 2).min(self.s.len());
                self.push(es, self.i, Tok::Escape);
                let ns = self.i;
                return self.string_rest(ns, q, multiline);
            }
            if c == q {
                self.i += 1;
                break;
            }
            if c == b'\n' && !multiline {
                break;
            }
            self.i += 1;
        }
        self.push(st, self.i, Tok::String);
    }
    fn string_rest(&mut self, st: usize, q: u8, multiline: bool) {
        let mut st = st;
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c == b'\\' {
                self.push(st, self.i, Tok::String);
                let es = self.i;
                self.i = (self.i + 2).min(self.s.len());
                self.push(es, self.i, Tok::Escape);
                st = self.i;
                continue;
            }
            if c == q {
                self.i += 1;
                break;
            }
            if c == b'\n' && !multiline {
                break;
            }
            self.i += 1;
        }
        self.push(st, self.i, Tok::String);
    }
    fn number(&mut self) {
        let st = self.i;
        if self.peek(0) == b'0' && matches!(self.peek(1), b'x' | b'X' | b'b' | b'B') {
            self.i += 2;
        }
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c.is_ascii_alphanumeric() || c == b'_' || (c == b'.' && self.peek(1).is_ascii_digit()) {
                self.i += 1;
            } else {
                break;
            }
        }
        self.push(st, self.i, Tok::Number);
    }
    fn bracket(&mut self, c: u8) {
        let st = self.i;
        self.i += 1;
        if !self.rainbow {
            self.push(st, self.i, Tok::Punct);
            return;
        }
        let open = matches!(c, b'(' | b'[' | b'{');
        if !open {
            self.depth -= 1;
        }
        let d = self.depth.rem_euclid(3);
        if open {
            self.depth += 1;
        }
        let tok = match d {
            0 => Tok::Bracket1,
            1 => Tok::Bracket2,
            _ => Tok::Bracket3,
        };
        self.push(st, self.i, tok);
    }
    fn next_non_space(&self, from: usize) -> u8 {
        let mut j = from;
        while j < self.s.len() && (self.s[j] == b' ' || self.s[j] == b'\t') {
            j += 1;
        }
        *self.s.get(j).unwrap_or(&0)
    }
    fn prev_non_space(&self, before: usize) -> u8 {
        let mut j = before;
        while j > 0 {
            j -= 1;
            if self.s[j] != b' ' && self.s[j] != b'\t' {
                return self.s[j];
            }
        }
        0
    }
}

fn contains(list: &[&str], w: &str, ci: bool) -> bool {
    if ci {
        list.iter().any(|k| k.eq_ignore_ascii_case(w))
    } else {
        list.contains(&w)
    }
}

pub fn highlight(text: &str, lang: &Lang, rainbow: bool) -> Vec<Span> {
    let mut sc = Scanner { s: text.as_bytes(), text, i: 0, out: Vec::with_capacity(text.len() / 4), depth: 0, rainbow };
    match lang.mode {
        Mode::Code => code(&mut sc, lang),
        Mode::Json => json(&mut sc),
        Mode::Markup => markup(&mut sc),
        Mode::Markdown => markdown(&mut sc),
        Mode::Css => css(&mut sc),
        Mode::Yaml => yaml(&mut sc, lang),
        Mode::Ini => ini(&mut sc, lang),
        Mode::Plain => sc.push(0, text.len(), Tok::Text),
    }
    sc.out
}

fn code(sc: &mut Scanner, lang: &Lang) {
    let n = sc.s.len();
    let mut line_start = true;
    while sc.i < n {
        let c = sc.s[sc.i];
        if c == b'\n' {
            sc.i += 1;
            line_start = true;
            continue;
        }
        if c == b' ' || c == b'\t' || c == b'\r' {
            sc.i += 1;
            continue;
        }
        let at_line_start = line_start;
        line_start = false;
        if let Some((open, close)) = lang.block_comment {
            if sc.starts(open) {
                sc.i += open.len();
                let st = sc.i - open.len();
                sc.i = st;
                sc.i += open.len();
                match sc.text[sc.i..].find(close) {
                    Some(p) => sc.i += p + close.len(),
                    None => sc.i = n,
                }
                sc.push(st, sc.i, Tok::Comment);
                continue;
            }
        }
        if lang.line_comments.iter().any(|lc| if lang.case_insensitive { sc.starts_ci(lc) } else { sc.starts(lc) }) {
            sc.to_eol(Tok::Comment);
            continue;
        }
        if lang.preprocessor && c == b'#' && at_line_start {
            sc.to_eol(Tok::Annotation);
            continue;
        }
        if lang.triple_quotes && (sc.starts("\"\"\"") || sc.starts("'''")) {
            let q = &sc.text[sc.i..sc.i + 3].to_string();
            let st = sc.i;
            sc.i += 3;
            match sc.text[sc.i..].find(q.as_str()) {
                Some(p) => sc.i += p + 3,
                None => sc.i = n,
            }
            sc.push(st, sc.i, Tok::String);
            continue;
        }
        if lang.quotes.as_bytes().contains(&c) {
            // Rust lifetimes 'a are not strings
            if c == b'\'' && lang.id == "rust" && is_ident_start(sc.peek(1)) && sc.peek(2) != b'\'' {
                let st = sc.i;
                sc.i += 1;
                while sc.i < n && is_ident(sc.s[sc.i]) {
                    sc.i += 1;
                }
                sc.push(st, sc.i, Tok::Annotation);
                continue;
            }
            sc.string(c, c == b'`');
            continue;
        }
        if c.is_ascii_digit() {
            sc.number();
            continue;
        }
        if let Some(a) = lang.annotation_char {
            if c == a as u8 && (is_ident_start(sc.peek(1)) || (a == '#' && sc.peek(1) == b'[')) {
                let st = sc.i;
                sc.i += 1;
                if a == '#' {
                    // Rust attribute #[...]
                    let mut d = 0;
                    while sc.i < n {
                        match sc.s[sc.i] {
                            b'[' => d += 1,
                            b']' => {
                                d -= 1;
                                if d == 0 {
                                    sc.i += 1;
                                    break;
                                }
                            }
                            b'\n' => break,
                            _ => {}
                        }
                        sc.i += 1;
                    }
                } else {
                    while sc.i < n && (is_ident(sc.s[sc.i]) || sc.s[sc.i] == b'.') {
                        sc.i += 1;
                    }
                }
                sc.push(st, sc.i, Tok::Annotation);
                continue;
            }
        }
        if let Some(vp) = lang.var_prefix {
            if c == vp as u8 && (is_ident_start(sc.peek(1)) || sc.peek(1) == b'{' || sc.peek(1) == b'(') {
                let st = sc.i;
                sc.i += 1;
                if sc.peek(0) == b'{' || sc.peek(0) == b'(' {
                    let close = if sc.peek(0) == b'{' { b'}' } else { b')' };
                    while sc.i < n && sc.s[sc.i] != close && sc.s[sc.i] != b'\n' {
                        sc.i += 1;
                    }
                    sc.i = (sc.i + 1).min(n);
                } else {
                    while sc.i < n && (is_ident(sc.s[sc.i]) || sc.s[sc.i] == b':') {
                        sc.i += 1;
                    }
                    if vp == '%' && sc.peek(0) == b'%' {
                        sc.i += 1;
                    }
                }
                let w = &sc.text[st..sc.i];
                let tok = if contains(lang.constants, w, true) { Tok::Constant } else { Tok::Variable };
                sc.push(st, sc.i, tok);
                continue;
            }
        }
        if is_ident_start(c) || (c == b'-' && lang.id == "powershell" && sc.peek(1).is_ascii_alphabetic()) {
            let st = sc.i;
            sc.i += 1;
            while sc.i < n && (is_ident(sc.s[sc.i]) || (lang.id == "powershell" && sc.s[sc.i] == b'-' && is_ident(sc.peek(1)))) {
                sc.i += 1;
            }
            // non-sealed
            if lang.id == "java" && &sc.text[st..sc.i] == "non" && sc.starts("-sealed") {
                sc.i += 7;
            }
            let w = &sc.text[st..sc.i];
            let ci = lang.case_insensitive;
            let prev = sc.prev_non_space(st);
            let next = sc.next_non_space(sc.i);
            let tok = if contains(lang.keywords, w, ci) {
                Tok::Keyword
            } else if contains(lang.types, w, ci) {
                Tok::Keyword
            } else if contains(lang.constants, w, ci) {
                Tok::Constant
            } else if next == b'(' {
                if lang.caps_are_types && w.as_bytes()[0].is_ascii_uppercase() && sc.text[..st].trim_end().ends_with("new") {
                    Tok::Type
                } else {
                    Tok::Function
                }
            } else if w.len() > 1 && w.bytes().all(|b| b.is_ascii_uppercase() || b == b'_' || b.is_ascii_digit()) && w.bytes().any(|b| b.is_ascii_uppercase()) {
                Tok::Constant
            } else if lang.caps_are_types && w.as_bytes()[0].is_ascii_uppercase() {
                Tok::Type
            } else if prev == b'.' {
                Tok::Property
            } else if next == b'!' && lang.id == "rust" {
                Tok::Function
            } else {
                Tok::Variable
            };
            sc.push(st, sc.i, tok);
            continue;
        }
        match c {
            b'(' | b')' | b'[' | b']' | b'{' | b'}' => sc.bracket(c),
            b'.' | b',' | b';' => {
                sc.push(sc.i, sc.i + 1, Tok::Punct);
                sc.i += 1;
            }
            _ => {
                let st = sc.i;
                sc.i += 1;
                // UTF-8 continuation bytes
                while sc.i < n && (sc.s[sc.i] & 0xC0) == 0x80 {
                    sc.i += 1;
                }
                let tok = if b"+-*/%=<>!&|^~?:".contains(&c) { Tok::Operator } else { Tok::Text };
                sc.push(st, sc.i, tok);
            }
        }
    }
}

fn json(sc: &mut Scanner) {
    let n = sc.s.len();
    while sc.i < n {
        let c = sc.s[sc.i];
        if sc.starts("//") {
            sc.to_eol(Tok::Comment);
        } else if sc.starts("/*") {
            sc.until("*/", Tok::Comment);
        } else if c == b'"' {
            let st = sc.i;
            sc.string(b'"', false);
            if sc.next_non_space(sc.i) == b':' {
                // retag as property
                for sp in sc.out.iter_mut().rev() {
                    if sp.start < st {
                        break;
                    }
                    if sp.tok == Tok::String {
                        sp.tok = Tok::Property;
                    }
                }
            }
        } else if c.is_ascii_digit() || (c == b'-' && sc.peek(1).is_ascii_digit()) {
            sc.i += if c == b'-' { 1 } else { 0 };
            sc.number();
        } else if is_ident_start(c) {
            let st = sc.i;
            while sc.i < n && is_ident(sc.s[sc.i]) {
                sc.i += 1;
            }
            sc.push(st, sc.i, Tok::Constant);
        } else if matches!(c, b'{' | b'}' | b'[' | b']') {
            sc.bracket(c);
        } else {
            let st = sc.i;
            sc.i += 1;
            sc.push(st, sc.i, Tok::Punct);
        }
    }
}

fn markup(sc: &mut Scanner) {
    let n = sc.s.len();
    while sc.i < n {
        if sc.starts("<!--") {
            sc.until("-->", Tok::Comment);
        } else if sc.starts("<![CDATA[") {
            sc.until("]]>", Tok::String);
        } else if sc.s[sc.i] == b'<' && (is_ident_start(sc.peek(1)) || matches!(sc.peek(1), b'/' | b'?' | b'!')) {
            let st = sc.i;
            sc.i += 1;
            while sc.i < n && matches!(sc.s[sc.i], b'/' | b'?' | b'!') {
                sc.i += 1;
            }
            sc.push(st, sc.i, Tok::Punct);
            let ts = sc.i;
            while sc.i < n && (is_ident(sc.s[sc.i]) || matches!(sc.s[sc.i], b'-' | b':' | b'.')) {
                sc.i += 1;
            }
            sc.push(ts, sc.i, Tok::Tag);
            // attributes
            while sc.i < n && sc.s[sc.i] != b'>' {
                let c = sc.s[sc.i];
                if c == b'"' || c == b'\'' {
                    sc.string(c, true);
                } else if is_ident_start(c) {
                    let a = sc.i;
                    while sc.i < n && (is_ident(sc.s[sc.i]) || matches!(sc.s[sc.i], b'-' | b':' | b'.' | b'@')) {
                        sc.i += 1;
                    }
                    sc.push(a, sc.i, Tok::Attribute);
                } else if c == b'/' || c == b'?' || c == b'=' {
                    sc.push(sc.i, sc.i + 1, Tok::Punct);
                    sc.i += 1;
                } else {
                    sc.i += 1;
                }
            }
            if sc.i < n {
                sc.push(sc.i, sc.i + 1, Tok::Punct);
                sc.i += 1;
            }
        } else if sc.s[sc.i] == b'&' {
            let st = sc.i;
            while sc.i < n && sc.s[sc.i] != b';' && !sc.s[sc.i].is_ascii_whitespace() && sc.i - st < 10 {
                sc.i += 1;
            }
            sc.i = (sc.i + 1).min(n);
            sc.push(st, sc.i, Tok::Escape);
        } else {
            let st = sc.i;
            while sc.i < n && sc.s[sc.i] != b'<' && sc.s[sc.i] != b'&' {
                sc.i += 1;
            }
            sc.push(st, sc.i, Tok::Text);
        }
    }
}

fn markdown(sc: &mut Scanner) {
    let n = sc.s.len();
    let mut in_fence = false;
    while sc.i < n {
        let ls = sc.i;
        let le = sc.text[ls..].find('\n').map(|p| ls + p).unwrap_or(n);
        let line = &sc.text[ls..le];
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_fence = !in_fence;
            sc.push(ls, le, Tok::Keyword);
        } else if in_fence {
            sc.push(ls, le, Tok::String);
        } else if t.starts_with('#') {
            sc.push(ls, le, Tok::Heading);
        } else if t.starts_with('>') {
            sc.push(ls, le, Tok::Comment);
        } else {
            let mut j = ls;
            if t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ") {
                let off = line.len() - t.len();
                sc.push(ls + off, ls + off + 1, Tok::Keyword);
                j = ls + off + 1;
            }
            let b = sc.s;
            while j < le {
                let c = b[j];
                if c == b'`' {
                    let e = sc.text[j + 1..le].find('`').map(|p| j + 1 + p + 1).unwrap_or(le);
                    sc.push(j, e, Tok::String);
                    j = e;
                } else if (c == b'*' || c == b'_') && j + 1 < le && b[j + 1] == c {
                    let pat = if c == b'*' { "**" } else { "__" };
                    let e = sc.text[j + 2..le].find(pat).map(|p| j + 2 + p + 2).unwrap_or(j + 2);
                    let mut st = sc.out.len();
                    sc.push(j, e, Tok::Keyword);
                    if st < sc.out.len() {
                        st = 0;
                    }
                    let _ = st;
                    j = e;
                } else if c == b'[' {
                    if let Some(p) = sc.text[j..le].find("](") {
                        let close = sc.text[j + p..le].find(')').map(|q| j + p + q + 1).unwrap_or(le);
                        sc.push(j, j + p + 1, Tok::Function);
                        sc.push(j + p + 1, close, Tok::Property);
                        j = close;
                    } else {
                        sc.push(j, j + 1, Tok::Text);
                        j += 1;
                    }
                } else {
                    let st = j;
                    j += 1;
                    while j < le && !matches!(b[j], b'`' | b'*' | b'_' | b'[') {
                        j += 1;
                    }
                    sc.push(st, j, Tok::Text);
                }
            }
        }
        sc.i = (le + 1).min(n);
        if le < n {
            sc.push(le, le + 1, Tok::Text);
        }
    }
}

fn css(sc: &mut Scanner) {
    let n = sc.s.len();
    let mut in_block = 0;
    while sc.i < n {
        let c = sc.s[sc.i];
        if sc.starts("/*") {
            sc.until("*/", Tok::Comment);
        } else if sc.starts("//") {
            sc.to_eol(Tok::Comment);
        } else if c == b'"' || c == b'\'' {
            sc.string(c, false);
        } else if c == b'{' {
            in_block += 1;
            sc.bracket(c);
        } else if c == b'}' {
            in_block -= 1;
            sc.bracket(c);
        } else if c == b'@' {
            let st = sc.i;
            sc.i += 1;
            while sc.i < n && (is_ident(sc.s[sc.i]) || sc.s[sc.i] == b'-') {
                sc.i += 1;
            }
            sc.push(st, sc.i, Tok::Keyword);
        } else if c == b'#' && in_block > 0 {
            let st = sc.i;
            sc.i += 1;
            while sc.i < n && sc.s[sc.i].is_ascii_hexdigit() {
                sc.i += 1;
            }
            sc.push(st, sc.i, Tok::Number);
        } else if c.is_ascii_digit() || (c == b'.' && sc.peek(1).is_ascii_digit()) {
            sc.number();
            let st = sc.i;
            while sc.i < n && (sc.s[sc.i].is_ascii_alphabetic() || sc.s[sc.i] == b'%') {
                sc.i += 1;
            }
            sc.push(st, sc.i, Tok::Keyword);
        } else if is_ident_start(c) || c == b'-' || c == b'$' {
            let st = sc.i;
            while sc.i < n && (is_ident(sc.s[sc.i]) || sc.s[sc.i] == b'-' || sc.s[sc.i] == b'$') {
                sc.i += 1;
            }
            let tok = if in_block > 0 {
                if sc.next_non_space(sc.i) == b':' {
                    Tok::Property
                } else if sc.next_non_space(sc.i) == b'(' {
                    Tok::Function
                } else {
                    Tok::Constant
                }
            } else {
                Tok::Tag
            };
            sc.push(st, sc.i, tok);
        } else if (c == b'.' || c == b'#' || c == b':') && in_block == 0 {
            let st = sc.i;
            sc.i += 1;
            while sc.i < n && (is_ident(sc.s[sc.i]) || sc.s[sc.i] == b'-' || sc.s[sc.i] == b':') {
                sc.i += 1;
            }
            sc.push(st, sc.i, Tok::Attribute);
        } else {
            sc.push(sc.i, sc.i + 1, Tok::Punct);
            sc.i += 1;
        }
    }
}

fn yaml(sc: &mut Scanner, lang: &Lang) {
    let n = sc.s.len();
    while sc.i < n {
        let ls = sc.i;
        let le = sc.text[ls..].find('\n').map(|p| ls + p).unwrap_or(n);
        let line = &sc.text[ls..le];
        let t = line.trim_start();
        let off = line.len() - t.len();
        if t.starts_with('#') {
            sc.push(ls + off, le, Tok::Comment);
        } else if t.starts_with("---") || t.starts_with("...") {
            sc.push(ls, le, Tok::Keyword);
        } else {
            let mut j = ls + off;
            if t.starts_with("- ") {
                sc.push(j, j + 1, Tok::Punct);
                j += 2;
            }
            // key:
            let rest = &sc.text[j..le];
            if let Some(p) = rest.find(':') {
                let key = &rest[..p];
                if !key.is_empty() && !key.contains('"') && !key.contains('\'') && !key.contains(" #") && (p + 1 == rest.len() || rest.as_bytes()[p + 1] == b' ') {
                    sc.push(j, j + p, Tok::Property);
                    sc.push(j + p, j + p + 1, Tok::Punct);
                    j += p + 1;
                }
            }
            let val = &sc.text[j..le];
            let vt = val.trim();
            let vs = j + (val.len() - val.trim_start().len());
            let (vtxt, comment_at) = match val.find(" #") {
                Some(p) => (&val[..p], Some(j + p + 1)),
                None => (val, None),
            };
            let vtt = vtxt.trim();
            if !vt.is_empty() {
                let ve = vs + vtt.len();
                let tok = if vtt.starts_with('"') || vtt.starts_with('\'') {
                    Tok::String
                } else if vtt.parse::<f64>().is_ok() {
                    Tok::Number
                } else if contains(lang.constants, vtt, true) {
                    Tok::Constant
                } else if vtt.starts_with('&') || vtt.starts_with('*') || vtt.starts_with('!') {
                    Tok::Annotation
                } else if vtt == "|" || vtt == ">" || vtt == "|-" || vtt == ">-" {
                    Tok::Keyword
                } else {
                    Tok::String
                };
                sc.push(vs, ve.min(le), tok);
            }
            if let Some(c) = comment_at {
                sc.push(c, le, Tok::Comment);
            }
        }
        sc.i = (le + 1).min(n);
    }
}

fn ini(sc: &mut Scanner, lang: &Lang) {
    let n = sc.s.len();
    while sc.i < n {
        let ls = sc.i;
        let le = sc.text[ls..].find('\n').map(|p| ls + p).unwrap_or(n);
        let line = &sc.text[ls..le];
        let t = line.trim_start();
        let off = line.len() - t.len();
        if lang.line_comments.iter().any(|c| t.starts_with(c)) {
            sc.push(ls + off, le, Tok::Comment);
        } else if t.starts_with('[') {
            sc.push(ls + off, le, Tok::Type);
        } else if let Some(p) = line.find(|c| c == '=' || c == ':') {
            sc.push(ls, ls + p, Tok::Property);
            sc.push(ls + p, ls + p + 1, Tok::Operator);
            let v = line[p + 1..].trim();
            let tok = if v.starts_with('"') || v.starts_with('\'') {
                Tok::String
            } else if v.parse::<f64>().is_ok() {
                Tok::Number
            } else if v == "true" || v == "false" {
                Tok::Constant
            } else {
                Tok::String
            };
            sc.push(ls + p + 1, le, tok);
        } else {
            sc.push(ls, le, Tok::Text);
        }
        sc.i = (le + 1).min(n);
    }
}
