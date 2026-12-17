//! Standard-library completion data for the non-Java languages (C, C++, Python, JS/TS, Go,
//! Rust, C#, Kotlin, Lua, Ruby, PHP, Dart).
//!
//! One entry per line: `<kind> <name> <detail...> [@<import>]`
//!   kind: f function, t type, T generic type (inserts `<>`), c constant, m module/namespace,
//!         v field/variable
//!   name: `printf` (global), `math.sqrt` / `std::vector` (qualified: offered after `math.` /
//!         `std::`), `.append` (a method on any value: offered after a `.`)
//!   @x:   what to import when the item is accepted; C/C++ `@stdio.h` → `#include <stdio.h>`,
//!         Python/Go/... → the language's import line (see `import_line`).

use crate::completion::{CKind, Item};

pub struct Entry {
    pub kind: char,
    /// "math", "std", "" (global) or "." (member)
    pub qual: &'static str,
    pub name: &'static str,
    pub detail: &'static str,
    pub import: &'static str,
}

fn parse(src: &'static str) -> Vec<Entry> {
    let mut v = Vec::new();
    for line in src.lines() {
        let line = line.trim();
        if line.len() < 3 || line.starts_with('#') && !line.starts_with("#!") {
            continue;
        }
        let (kind, rest) = line.split_at(1);
        let rest = rest.trim_start();
        let (full, rest) = rest.split_once(' ').unwrap_or((rest, ""));
        let (detail, import) = match rest.rsplit_once(" @") {
            Some((d, i)) => (d.trim(), i.trim()),
            None if rest.starts_with('@') => ("", rest[1..].trim()),
            None => (rest.trim(), ""),
        };
        let (qual, name) = if let Some(n) = full.strip_prefix('.') {
            (".", n)
        } else if let Some((q, n)) = full.rsplit_once("::") {
            (q, n)
        } else if let Some((q, n)) = full.rsplit_once('.') {
            (q, n)
        } else {
            ("", full)
        };
        v.push(Entry { kind: kind.chars().next().unwrap_or('f'), qual, name, detail, import });
    }
    v
}

fn data(lang: &str) -> &'static str {
    match lang {
        "c" => C,
        "cpp" => CPP,
        "python" => PYTHON,
        "javascript" => JS,
        "typescript" => JS_TS,
        "go" => GO,
        "rust" => RUST,
        "csharp" => CSHARP,
        "kotlin" => KOTLIN,
        "lua" => LUA,
        "ruby" => RUBY,
        "php" => PHP,
        "dart" => DART,
        _ => "",
    }
}

/// Parsed entries of a language (cached).
pub fn entries(lang: &str) -> &'static [Entry] {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, &'static [Entry]>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut c = cache.lock().unwrap();
    if let Some(e) = c.get(lang) {
        return e;
    }
    let mut v = parse(data(lang));
    if lang == "cpp" {
        // C++ has the whole C library too
        v.extend(parse(C));
    }
    if lang == "typescript" {
        v.extend(parse(JS));
    }
    let leaked: &'static [Entry] = Box::leak(v.into_boxed_slice());
    c.insert(lang.to_string(), leaked);
    leaked
}

/// The import line for `what` (`stdio.h`, `math`, `fmt`, ...), or None.
pub fn import_line(lang: &str, what: &str) -> Option<String> {
    if what.is_empty() {
        return None;
    }
    Some(match lang {
        "c" | "cpp" => format!("#include <{what}>"),
        "python" => {
            if what.starts_with("from ") || what.starts_with("import ") {
                what.to_string()
            } else {
                format!("import {what}")
            }
        }
        "go" => format!("import \"{what}\""),
        "rust" => format!("use {what};"),
        "csharp" => format!("using {what};"),
        "kotlin" | "dart" => {
            if lang == "dart" {
                format!("import '{what}';")
            } else {
                format!("import {what}")
            }
        }
        "php" => format!("use {what};"),
        "ruby" => format!("require '{what}'"),
        "javascript" | "typescript" => what.to_string(),
        _ => return None,
    })
}

fn item_of(e: &Entry, lang: &str, qualify: Option<&str>) -> Item {
    let (kind, insert) = match e.kind {
        'f' if e.name.ends_with('!') => (CKind::Method, format!("{}($0)", e.name)),
        'f' => (CKind::Method, format!("{}($0)", e.name)),
        'T' => (CKind::Class, format!("{}<$0>", e.name)),
        't' => (CKind::Class, e.name.to_string()),
        'c' => (CKind::Constant, e.name.to_string()),
        'm' => (CKind::Module, e.name.to_string()),
        _ => (CKind::Field, e.name.to_string()),
    };
    let insert = match qualify {
        Some(q) => format!("{q}{insert}"),
        None => insert,
    };
    let mut it = Item::new(e.name, kind, e.detail, insert);
    // a hint where it comes from, like VS Code's "auto-import from ..."
    if !e.import.is_empty() {
        it.import = import_line(lang, e.import);
        if it.detail.is_empty() {
            it.detail = e.import.to_string();
        } else if lang == "c" || lang == "cpp" {
            it.detail = format!("{}  ·  <{}>", e.detail, e.import);
        }
    }
    it
}

/// Completion items from the library tables.
/// `qual`: the word before `.` / `::` when completing a member (e.g. "math", "std", "s").
pub fn items(lang: &str, qual: Option<&str>, text: &str) -> Vec<Item> {
    let es = entries(lang);
    let mut out = Vec::new();
    match qual {
        Some(q) => {
            let mut known = false;
            let tail1 = format!("::{q}");
            let tail2 = format!(".{q}");
            for e in es.iter().filter(|e| e.qual != "." && (e.qual == q || e.qual.ends_with(&tail1) || e.qual.ends_with(&tail2))) {
                known = true;
                let mut it = item_of(e, lang, None);
                // Python / Go: accepting `math.sqrt` imports `math`
                if it.import.is_none() && matches!(lang, "python" | "go") && !q.is_empty() {
                    it.import = import_line(lang, q);
                }
                out.push(it);
            }
            if !known {
                // a value: its methods (all types mixed, like a dynamic language's word list)
                for e in es.iter().filter(|e| e.qual == ".") {
                    let mut it = item_of(e, lang, None);
                    it.score = -2;
                    out.push(it);
                }
            }
        }
        None => {
            let using_std = text.contains("using namespace std");
            for e in es.iter() {
                if e.qual == "." {
                    continue;
                }
                if e.qual.is_empty() {
                    out.push(item_of(e, lang, None));
                } else if lang == "cpp" && e.qual == "std" {
                    // std:: items at top level: `vector` → `std::vector<>` (unless `using namespace std`)
                    let mut it = item_of(e, lang, if using_std { None } else { Some("std::") });
                    it.score = -1;
                    out.push(it);
                }
            }
        }
    }
    out
}

// ====================================================================== data

const C: &str = r#"
f printf int printf(const char *fmt, ...) @stdio.h
f fprintf int fprintf(FILE *f, const char *fmt, ...) @stdio.h
f sprintf int sprintf(char *buf, const char *fmt, ...) @stdio.h
f snprintf int snprintf(char *buf, size_t n, const char *fmt, ...) @stdio.h
f scanf int scanf(const char *fmt, ...) @stdio.h
f fscanf int fscanf(FILE *f, const char *fmt, ...) @stdio.h
f sscanf int sscanf(const char *s, const char *fmt, ...) @stdio.h
f puts int puts(const char *s) @stdio.h
f putchar int putchar(int c) @stdio.h
f getchar int getchar(void) @stdio.h
f fgets char *fgets(char *buf, int n, FILE *f) @stdio.h
f fputs int fputs(const char *s, FILE *f) @stdio.h
f fopen FILE *fopen(const char *path, const char *mode) @stdio.h
f fclose int fclose(FILE *f) @stdio.h
f fread size_t fread(void *p, size_t size, size_t n, FILE *f) @stdio.h
f fwrite size_t fwrite(const void *p, size_t size, size_t n, FILE *f) @stdio.h
f fseek int fseek(FILE *f, long off, int whence) @stdio.h
f ftell long ftell(FILE *f) @stdio.h
f rewind void rewind(FILE *f) @stdio.h
f fflush int fflush(FILE *f) @stdio.h
f fgetc int fgetc(FILE *f) @stdio.h
f fputc int fputc(int c, FILE *f) @stdio.h
f feof int feof(FILE *f) @stdio.h
f perror void perror(const char *s) @stdio.h
f remove int remove(const char *path) @stdio.h
f rename int rename(const char *old, const char *new) @stdio.h
t FILE file stream @stdio.h
v stdin FILE *stdin @stdio.h
v stdout FILE *stdout @stdio.h
v stderr FILE *stderr @stdio.h
c EOF end of file @stdio.h
c SEEK_SET @stdio.h
c SEEK_END @stdio.h
c SEEK_CUR @stdio.h
f malloc void *malloc(size_t size) @stdlib.h
f calloc void *calloc(size_t n, size_t size) @stdlib.h
f realloc void *realloc(void *p, size_t size) @stdlib.h
f free void free(void *p) @stdlib.h
f exit void exit(int status) @stdlib.h
f abort void abort(void) @stdlib.h
f atexit int atexit(void (*fn)(void)) @stdlib.h
f atoi int atoi(const char *s) @stdlib.h
f atol long atol(const char *s) @stdlib.h
f atof double atof(const char *s) @stdlib.h
f strtol long strtol(const char *s, char **end, int base) @stdlib.h
f strtoul unsigned long strtoul(const char *s, char **end, int base) @stdlib.h
f strtod double strtod(const char *s, char **end) @stdlib.h
f rand int rand(void) @stdlib.h
f srand void srand(unsigned seed) @stdlib.h
f abs int abs(int x) @stdlib.h
f labs long labs(long x) @stdlib.h
f qsort void qsort(void *base, size_t n, size_t size, int (*cmp)(const void *, const void *)) @stdlib.h
f bsearch void *bsearch(const void *key, const void *base, size_t n, size_t size, int (*cmp)(const void *, const void *)) @stdlib.h
f getenv char *getenv(const char *name) @stdlib.h
f system int system(const char *cmd) @stdlib.h
c EXIT_SUCCESS @stdlib.h
c EXIT_FAILURE @stdlib.h
c RAND_MAX @stdlib.h
c NULL null pointer @stddef.h
t size_t unsigned size type @stddef.h
t ptrdiff_t @stddef.h
f strlen size_t strlen(const char *s) @string.h
f strcpy char *strcpy(char *dst, const char *src) @string.h
f strncpy char *strncpy(char *dst, const char *src, size_t n) @string.h
f strcat char *strcat(char *dst, const char *src) @string.h
f strncat char *strncat(char *dst, const char *src, size_t n) @string.h
f strcmp int strcmp(const char *a, const char *b) @string.h
f strncmp int strncmp(const char *a, const char *b, size_t n) @string.h
f strchr char *strchr(const char *s, int c) @string.h
f strrchr char *strrchr(const char *s, int c) @string.h
f strstr char *strstr(const char *s, const char *sub) @string.h
f strtok char *strtok(char *s, const char *delim) @string.h
f strdup char *strdup(const char *s) @string.h
f strerror char *strerror(int err) @string.h
f memcpy void *memcpy(void *dst, const void *src, size_t n) @string.h
f memmove void *memmove(void *dst, const void *src, size_t n) @string.h
f memset void *memset(void *p, int c, size_t n) @string.h
f memcmp int memcmp(const void *a, const void *b, size_t n) @string.h
f memchr void *memchr(const void *p, int c, size_t n) @string.h
f sqrt double sqrt(double x) @math.h
f pow double pow(double x, double y) @math.h
f fabs double fabs(double x) @math.h
f floor double floor(double x) @math.h
f ceil double ceil(double x) @math.h
f round double round(double x) @math.h
f fmod double fmod(double x, double y) @math.h
f sin double sin(double x) @math.h
f cos double cos(double x) @math.h
f tan double tan(double x) @math.h
f asin double asin(double x) @math.h
f acos double acos(double x) @math.h
f atan double atan(double x) @math.h
f atan2 double atan2(double y, double x) @math.h
f exp double exp(double x) @math.h
f log double log(double x) @math.h
f log10 double log10(double x) @math.h
f log2 double log2(double x) @math.h
f hypot double hypot(double x, double y) @math.h
f fmin double fmin(double a, double b) @math.h
f fmax double fmax(double a, double b) @math.h
c M_PI pi @math.h
c INFINITY @math.h
c NAN @math.h
f isalpha int isalpha(int c) @ctype.h
f isdigit int isdigit(int c) @ctype.h
f isalnum int isalnum(int c) @ctype.h
f isspace int isspace(int c) @ctype.h
f isupper int isupper(int c) @ctype.h
f islower int islower(int c) @ctype.h
f ispunct int ispunct(int c) @ctype.h
f toupper int toupper(int c) @ctype.h
f tolower int tolower(int c) @ctype.h
f time time_t time(time_t *t) @time.h
f clock clock_t clock(void) @time.h
f difftime double difftime(time_t a, time_t b) @time.h
f localtime struct tm *localtime(const time_t *t) @time.h
f strftime size_t strftime(char *buf, size_t n, const char *fmt, const struct tm *tm) @time.h
t time_t @time.h
t clock_t @time.h
c CLOCKS_PER_SEC @time.h
t bool @stdbool.h
c true @stdbool.h
c false @stdbool.h
t int8_t @stdint.h
t int16_t @stdint.h
t int32_t @stdint.h
t int64_t @stdint.h
t uint8_t @stdint.h
t uint16_t @stdint.h
t uint32_t @stdint.h
t uint64_t @stdint.h
t uintptr_t @stdint.h
c INT_MAX @limits.h
c INT_MIN @limits.h
c LONG_MAX @limits.h
c UINT_MAX @limits.h
c CHAR_BIT @limits.h
f assert void assert(int expr) @assert.h
v errno int errno @errno.h
f signal void (*signal(int sig, void (*fn)(int)))(int) @signal.h
f va_start void va_start(va_list ap, last) @stdarg.h
f va_arg type va_arg(va_list ap, type) @stdarg.h
f va_end void va_end(va_list ap) @stdarg.h
t va_list @stdarg.h
"#;

const CPP: &str = r#"
m std standard library namespace
v std::cout std::ostream @iostream
v std::cin std::istream @iostream
v std::cerr std::ostream @iostream
v std::endl end line + flush @iostream
f std::getline istream &getline(istream &in, string &s) @string
t std::string std::string @string
f std::to_string string to_string(value) @string
f std::stoi int stoi(const string &s) @string
f std::stol long stol(const string &s) @string
f std::stod double stod(const string &s) @string
t std::string_view @string_view
T std::vector dynamic array @vector
T std::array fixed array @array
T std::map ordered map @map
T std::unordered_map hash map @unordered_map
T std::set ordered set @set
T std::unordered_set hash set @unordered_set
T std::deque @deque
T std::list doubly linked list @list
T std::queue @queue
T std::priority_queue @queue
T std::stack @stack
T std::pair @utility
T std::tuple @tuple
T std::optional @optional
T std::variant @variant
T std::unique_ptr @memory
T std::shared_ptr @memory
T std::weak_ptr @memory
f std::make_unique unique_ptr<T> make_unique<T>(args...) @memory
f std::make_shared shared_ptr<T> make_shared<T>(args...) @memory
f std::make_pair pair make_pair(a, b) @utility
f std::move T &&move(T &x) @utility
f std::swap void swap(T &a, T &b) @utility
T std::function function wrapper @functional
f std::sort void sort(first, last[, cmp]) @algorithm
f std::stable_sort void stable_sort(first, last[, cmp]) @algorithm
f std::reverse void reverse(first, last) @algorithm
f std::find It find(first, last, value) @algorithm
f std::find_if It find_if(first, last, pred) @algorithm
f std::count size_t count(first, last, value) @algorithm
f std::count_if size_t count_if(first, last, pred) @algorithm
f std::min T min(a, b) @algorithm
f std::max T max(a, b) @algorithm
f std::min_element It min_element(first, last) @algorithm
f std::max_element It max_element(first, last) @algorithm
f std::fill void fill(first, last, value) @algorithm
f std::copy It copy(first, last, out) @algorithm
f std::transform It transform(first, last, out, fn) @algorithm
f std::remove_if It remove_if(first, last, pred) @algorithm
f std::unique It unique(first, last) @algorithm
f std::binary_search bool binary_search(first, last, value) @algorithm
f std::lower_bound It lower_bound(first, last, value) @algorithm
f std::upper_bound It upper_bound(first, last, value) @algorithm
f std::any_of bool any_of(first, last, pred) @algorithm
f std::all_of bool all_of(first, last, pred) @algorithm
f std::accumulate T accumulate(first, last, init) @numeric
f std::iota void iota(first, last, value) @numeric
f std::abs T abs(T x) @cmath
f std::sqrt double sqrt(double x) @cmath
f std::pow double pow(double x, double y) @cmath
t std::ifstream input file stream @fstream
t std::ofstream output file stream @fstream
t std::stringstream @sstream
t std::ostringstream @sstream
t std::istringstream @sstream
f std::setw setw(int n) @iomanip
f std::setprecision setprecision(int n) @iomanip
v std::fixed @iomanip
t std::thread @thread
t std::mutex @mutex
T std::lock_guard @mutex
T std::atomic @atomic
t std::runtime_error @stdexcept
t std::invalid_argument @stdexcept
t std::out_of_range @stdexcept
t std::exception @exception
m std::chrono time library @chrono
f std::chrono::steady_clock::now time_point now() @chrono
m std::filesystem filesystem library @filesystem
t std::size_t @cstddef
c std::nullopt @optional
f .push_back void push_back(value)
f .emplace_back T &emplace_back(args...)
f .pop_back void pop_back()
f .push void push(value)
f .pop void pop()
f .top T &top()
f .front T &front()
f .back T &back()
f .size size_t size()
f .empty bool empty()
f .clear void clear()
f .begin iterator begin()
f .end iterator end()
f .rbegin iterator rbegin()
f .rend iterator rend()
f .insert insert(...)
f .erase erase(...)
f .find iterator find(key)
f .count size_t count(key)
f .contains bool contains(key)
f .at T &at(index)
f .reserve void reserve(n)
f .resize void resize(n)
f .data T *data()
f .substr string substr(pos, len)
f .length size_t length()
f .append string &append(s)
f .c_str const char *c_str()
f .compare int compare(s)
f .get T *get()
f .reset void reset()
f .value T &value()
f .has_value bool has_value()
v .first first element
v .second second element
f .open void open(path)
f .close void close()
f .is_open bool is_open()
f .str string str()
f .join void join()
f .lock void lock()
f .unlock void unlock()
"#;

const PYTHON: &str = r#"
f print print(*values, sep=' ', end='\n')
f input str input(prompt='')
f len int len(obj)
f range range(start, stop, step)
f enumerate enumerate(iterable, start=0)
f zip zip(*iterables)
f map map(func, iterable)
f filter filter(func, iterable)
f sorted list sorted(iterable, key=None, reverse=False)
f reversed reversed(seq)
f sum sum(iterable, start=0)
f min min(iterable)
f max max(iterable)
f abs abs(x)
f round round(x, ndigits=None)
f any bool any(iterable)
f all bool all(iterable)
f isinstance bool isinstance(obj, cls)
f type type(obj)
f open open(file, mode='r', encoding=None)
f int int(x)
f float float(x)
f str str(obj)
f bool bool(x)
f list list(iterable)
f dict dict(**kwargs)
f set set(iterable)
f tuple tuple(iterable)
f repr str repr(obj)
f hasattr bool hasattr(obj, name)
f getattr getattr(obj, name, default)
f setattr setattr(obj, name, value)
f id int id(obj)
f hash int hash(obj)
f iter iter(obj)
f next next(it, default)
f divmod divmod(a, b)
f chr str chr(i)
f ord int ord(c)
f hex str hex(i)
f bin str bin(i)
f format str format(value, spec)
f super super()
f dir dir(obj)
f vars vars(obj)
f exit exit(code)
m math @math
m os @os
m sys @sys
m random @random
m json @json
m re @re
m time @time
m datetime @datetime
m pathlib @pathlib
m collections @collections
m itertools @itertools
m functools @functools
m subprocess @subprocess
m typing @typing
m dataclasses @dataclasses
m threading @threading
m sqlite3 @sqlite3
m csv @csv
m logging @logging
m argparse @argparse
m shutil @shutil
c math.pi 3.14159...
c math.e 2.71828...
c math.inf infinity
f math.sqrt float sqrt(x)
f math.pow float pow(x, y)
f math.floor int floor(x)
f math.ceil int ceil(x)
f math.sin float sin(x)
f math.cos float cos(x)
f math.tan float tan(x)
f math.atan2 float atan2(y, x)
f math.log float log(x, base)
f math.exp float exp(x)
f math.hypot float hypot(*coords)
f math.gcd int gcd(*ints)
f math.factorial int factorial(n)
f math.isclose bool isclose(a, b)
f random.random float random()
f random.randint int randint(a, b)
f random.choice choice(seq)
f random.shuffle shuffle(list)
f random.uniform float uniform(a, b)
f random.sample list sample(population, k)
f random.seed seed(a)
f os.listdir list listdir(path='.')
f os.getcwd str getcwd()
f os.makedirs makedirs(name, exist_ok=False)
f os.remove remove(path)
f os.getenv getenv(key, default=None)
m os.path path functions
v os.environ environment variables
f os.path.join str join(*paths)
f os.path.exists bool exists(path)
f os.path.isfile bool isfile(path)
f os.path.isdir bool isdir(path)
f os.path.basename str basename(path)
f os.path.dirname str dirname(path)
v sys.argv list of arguments
f sys.exit exit(code)
v sys.path module search path
v sys.stdin
v sys.stdout
f json.loads loads(s)
f json.dumps str dumps(obj, indent=None)
f json.load load(fp)
f json.dump dump(obj, fp, indent=None)
f re.match match(pattern, string)
f re.search search(pattern, string)
f re.findall list findall(pattern, string)
f re.sub str sub(pattern, repl, string)
f re.compile compile(pattern)
f re.split list split(pattern, string)
f time.time float time()
f time.sleep sleep(secs)
f time.perf_counter float perf_counter()
t datetime.datetime @datetime
t datetime.date @datetime
t datetime.timedelta @datetime
t pathlib.Path @pathlib
t collections.Counter @collections
t collections.defaultdict @collections
t collections.deque @collections
t collections.OrderedDict @collections
f collections.namedtuple namedtuple(name, fields) @collections
f functools.lru_cache decorator lru_cache(maxsize=128)
f functools.reduce reduce(func, iterable, initial)
f itertools.chain chain(*iterables)
f itertools.product product(*iterables, repeat=1)
f itertools.permutations permutations(iterable, r)
f itertools.combinations combinations(iterable, r)
f subprocess.run run(args, capture_output=False, text=False)
f dataclasses.dataclass decorator
t typing.List @typing
t typing.Dict @typing
t typing.Optional @typing
t typing.Any @typing
f .append append(x)
f .extend extend(iterable)
f .insert insert(i, x)
f .remove remove(x)
f .pop pop(i=-1)
f .clear clear()
f .index int index(x)
f .count int count(x)
f .sort sort(key=None, reverse=False)
f .reverse reverse()
f .copy copy()
f .keys keys()
f .values values()
f .items items()
f .get get(key, default=None)
f .update update(other)
f .setdefault setdefault(key, default)
f .add add(x)
f .discard discard(x)
f .union union(*others)
f .intersection intersection(*others)
f .split list split(sep=None)
f .join str join(iterable)
f .strip str strip(chars=None)
f .lstrip str lstrip()
f .rstrip str rstrip()
f .replace str replace(old, new)
f .startswith bool startswith(prefix)
f .endswith bool endswith(suffix)
f .find int find(sub)
f .upper str upper()
f .lower str lower()
f .title str title()
f .capitalize str capitalize()
f .format str format(*args, **kwargs)
f .isdigit bool isdigit()
f .isalpha bool isalpha()
f .encode bytes encode(encoding='utf-8')
f .decode str decode(encoding='utf-8')
f .read str read()
f .readline str readline()
f .readlines list readlines()
f .write write(s)
f .close close()
"#;

const JS: &str = r#"
m console console
f console.log log(...data)
f console.error error(...data)
f console.warn warn(...data)
f console.info info(...data)
f console.table table(data)
m Math math functions
f Math.floor floor(x)
f Math.ceil ceil(x)
f Math.round round(x)
f Math.random random()
f Math.max max(...values)
f Math.min min(...values)
f Math.abs abs(x)
f Math.sqrt sqrt(x)
f Math.pow pow(x, y)
f Math.sin sin(x)
f Math.cos cos(x)
f Math.atan2 atan2(y, x)
f Math.trunc trunc(x)
f Math.sign sign(x)
c Math.PI
c Math.E
m JSON JSON
f JSON.parse parse(text)
f JSON.stringify stringify(value, replacer, space)
m Object
f Object.keys keys(obj)
f Object.values values(obj)
f Object.entries entries(obj)
f Object.assign assign(target, ...sources)
f Object.freeze freeze(obj)
f Object.fromEntries fromEntries(entries)
m Array
f Array.isArray isArray(value)
f Array.from from(iterable)
f Array.of of(...items)
m Promise
f Promise.all all(promises)
f Promise.allSettled allSettled(promises)
f Promise.race race(promises)
f Promise.resolve resolve(value)
f Promise.reject reject(reason)
m Number
f Number.parseInt parseInt(s, radix)
f Number.parseFloat parseFloat(s)
f Number.isInteger isInteger(x)
f Number.isNaN isNaN(x)
c Number.MAX_SAFE_INTEGER
m process Node.js process
v process.argv
v process.env
f process.exit exit(code)
f process.cwd cwd()
f parseInt parseInt(s, radix)
f parseFloat parseFloat(s)
f isNaN isNaN(x)
f setTimeout setTimeout(fn, ms)
f setInterval setInterval(fn, ms)
f clearTimeout clearTimeout(id)
f clearInterval clearInterval(id)
f fetch fetch(url, options)
f require require(id)
f structuredClone structuredClone(value)
t Map
t Set
t WeakMap
t Date
t Error
t RegExp
t Promise
t String
t Number
t Boolean
t Symbol
t BigInt
c undefined
c NaN
c Infinity
f .push push(...items)
f .pop pop()
f .shift shift()
f .unshift unshift(...items)
f .slice slice(start, end)
f .splice splice(start, deleteCount, ...items)
f .concat concat(...items)
f .map map(fn)
f .filter filter(fn)
f .reduce reduce(fn, initial)
f .forEach forEach(fn)
f .find find(fn)
f .findIndex findIndex(fn)
f .some some(fn)
f .every every(fn)
f .includes includes(x)
f .indexOf indexOf(x)
f .join join(sep)
f .sort sort(compareFn)
f .reverse reverse()
f .flat flat(depth)
f .flatMap flatMap(fn)
f .at at(index)
v .length
f .split split(sep)
f .trim trim()
f .toUpperCase toUpperCase()
f .toLowerCase toLowerCase()
f .startsWith startsWith(s)
f .endsWith endsWith(s)
f .replace replace(pattern, replacement)
f .replaceAll replaceAll(pattern, replacement)
f .padStart padStart(n, s)
f .padEnd padEnd(n, s)
f .charAt charAt(i)
f .substring substring(start, end)
f .toString toString()
f .toFixed toFixed(digits)
f .get get(key)
f .set set(key, value)
f .has has(key)
f .delete delete(key)
f .add add(value)
f .clear clear()
f .keys keys()
f .values values()
f .entries entries()
f .then then(onFulfilled)
f .catch catch(onRejected)
f .finally finally(fn)
f .addEventListener addEventListener(type, listener)
f .querySelector querySelector(selector)
f .querySelectorAll querySelectorAll(selector)
v .textContent
v .innerHTML
v .classList
v .style
m document DOM document
f document.getElementById getElementById(id)
f document.querySelector querySelector(selector)
f document.querySelectorAll querySelectorAll(selector)
f document.createElement createElement(tag)
v document.body
m fs Node.js file system
f fs.readFileSync readFileSync(path, encoding)
f fs.writeFileSync writeFileSync(path, data)
f fs.existsSync existsSync(path)
f fs.mkdirSync mkdirSync(path, options)
f fs.readdirSync readdirSync(path)
m path Node.js paths
f path.join join(...paths)
f path.resolve resolve(...paths)
f path.basename basename(p)
f path.dirname dirname(p)
f path.extname extname(p)
"#;

const JS_TS: &str = r#"
T Array generic array
T Record Record<K, V>
T Partial Partial<T>
T Readonly Readonly<T>
T Pick Pick<T, K>
T Omit Omit<T, K>
T ReturnType ReturnType<F>
"#;

const GO: &str = r#"
m fmt @fmt
f fmt.Println Println(a ...any)
f fmt.Printf Printf(format string, a ...any)
f fmt.Sprintf string Sprintf(format string, a ...any)
f fmt.Print Print(a ...any)
f fmt.Errorf error Errorf(format string, a ...any)
f fmt.Scan Scan(a ...any)
f fmt.Scanln Scanln(a ...any)
f fmt.Fprintf Fprintf(w io.Writer, format string, a ...any)
m strings @strings
f strings.Split []string Split(s, sep string)
f strings.Join string Join(elems []string, sep string)
f strings.Contains bool Contains(s, substr string)
f strings.HasPrefix bool HasPrefix(s, prefix string)
f strings.HasSuffix bool HasSuffix(s, suffix string)
f strings.Replace string Replace(s, old, new string, n int)
f strings.ReplaceAll string ReplaceAll(s, old, new string)
f strings.ToUpper string ToUpper(s string)
f strings.ToLower string ToLower(s string)
f strings.TrimSpace string TrimSpace(s string)
f strings.Trim string Trim(s, cutset string)
f strings.Index int Index(s, substr string)
f strings.Fields []string Fields(s string)
f strings.Repeat string Repeat(s string, n int)
t strings.Builder
m strconv @strconv
f strconv.Itoa string Itoa(i int)
f strconv.Atoi (int, error) Atoi(s string)
f strconv.ParseFloat (float64, error) ParseFloat(s string, bitSize int)
f strconv.FormatInt string FormatInt(i int64, base int)
m os @os
f os.Exit Exit(code int)
f os.ReadFile ([]byte, error) ReadFile(name string)
f os.WriteFile error WriteFile(name string, data []byte, perm FileMode)
f os.Open (*File, error) Open(name string)
f os.Create (*File, error) Create(name string)
f os.Getenv string Getenv(key string)
f os.MkdirAll error MkdirAll(path string, perm FileMode)
v os.Args []string
v os.Stdin
v os.Stdout
m errors @errors
f errors.New error New(text string)
f errors.Is bool Is(err, target error)
m math @math
f math.Sqrt float64 Sqrt(x float64)
f math.Pow float64 Pow(x, y float64)
f math.Abs float64 Abs(x float64)
f math.Floor float64 Floor(x float64)
f math.Ceil float64 Ceil(x float64)
f math.Max float64 Max(x, y float64)
f math.Min float64 Min(x, y float64)
c math.Pi
c math.MaxInt
m time @time
f time.Now Time Now()
f time.Sleep Sleep(d Duration)
f time.Since Duration Since(t Time)
c time.Second
c time.Millisecond
m sort @sort
f sort.Ints Ints(x []int)
f sort.Strings Strings(x []string)
f sort.Slice Slice(x any, less func(i, j int) bool)
m sync @sync
t sync.WaitGroup
t sync.Mutex
m bufio @bufio
f bufio.NewScanner *Scanner NewScanner(r io.Reader)
f bufio.NewReader *Reader NewReader(r io.Reader)
m math/rand @math/rand
f rand.Intn int Intn(n int) @math/rand
m net/http @net/http
f http.Get (*Response, error) Get(url string) @net/http
f http.HandleFunc HandleFunc(pattern string, handler func(ResponseWriter, *Request)) @net/http
f http.ListenAndServe error ListenAndServe(addr string, handler Handler) @net/http
f len int len(v)
f cap int cap(v)
f append []T append(slice []T, elems ...T)
f make T make(t Type, size ...int)
f new *T new(Type)
f delete delete(m map[K]V, key K)
f copy int copy(dst, src []T)
f panic panic(v any)
f recover any recover()
f close close(c chan<- T)
f .Error string Error()
f .String string String()
f .Lock Lock()
f .Unlock Unlock()
f .Add Add(delta int)
f .Done Done()
f .Wait Wait()
f .Scan bool Scan()
f .Text string Text()
f .Close error Close()
f .WriteString (int, error) WriteString(s string)
"#;

const RUST: &str = r#"
f println! println!("{}", value)
f print! print!("{}", value)
f eprintln! eprintln!("{}", value)
f format! String format!("{}", value)
f vec! Vec<T> vec![...]
f panic! panic!("message")
f assert! assert!(cond)
f assert_eq! assert_eq!(left, right)
f todo! todo!()
f unimplemented! unimplemented!()
f matches! bool matches!(value, pattern)
f write! write!(f, "{}", value)
f writeln! writeln!(f, "{}", value)
f dbg! dbg!(expr)
T Vec growable array
T Option Some(T) / None
T Result Ok(T) / Err(E)
T Box heap pointer
T Rc reference counted @std::rc::Rc
T Arc atomic reference counted @std::sync::Arc
T RefCell @std::cell::RefCell
T Mutex @std::sync::Mutex
T HashMap hash map @std::collections::HashMap
T HashSet hash set @std::collections::HashSet
T BTreeMap ordered map @std::collections::BTreeMap
T BTreeSet @std::collections::BTreeSet
T VecDeque @std::collections::VecDeque
t String owned string
t PathBuf @std::path::PathBuf
t Path @std::path::Path
t File @std::fs::File
t Instant @std::time::Instant
t Duration @std::time::Duration
f Some Some(value)
f Ok Ok(value)
f Err Err(error)
c None
m std standard library
m std::fs file system
f std::fs::read_to_string io::Result<String> read_to_string(path)
f std::fs::write io::Result<()> write(path, contents)
f std::fs::create_dir_all io::Result<()> create_dir_all(path)
f std::fs::read_dir io::Result<ReadDir> read_dir(path)
m std::io input / output
f std::io::stdin Stdin stdin()
f std::io::stdout Stdout stdout()
m std::env environment
f std::env::args Args args()
f std::env::var Result<String> var(key)
m std::thread
f std::thread::spawn JoinHandle spawn(f)
f std::thread::sleep sleep(dur)
m std::process
f std::process::exit ! exit(code)
f String::new String new()
f String::from String from(s)
f String::with_capacity String with_capacity(n)
f Vec::new Vec<T> new()
f Vec::with_capacity Vec<T> with_capacity(n)
f HashMap::new HashMap<K, V> new()
f Box::new Box<T> new(x)
f Instant::now Instant now()
f Duration::from_millis Duration from_millis(ms)
f Duration::from_secs Duration from_secs(s)
f .unwrap T unwrap()
f .expect T expect(msg)
f .unwrap_or T unwrap_or(default)
f .unwrap_or_default T unwrap_or_default()
f .is_some bool is_some()
f .is_none bool is_none()
f .is_ok bool is_ok()
f .is_err bool is_err()
f .map map(f)
f .and_then and_then(f)
f .ok_or ok_or(err)
f .clone T clone()
f .to_string String to_string()
f .to_owned to_owned()
f .as_str &str as_str()
f .len usize len()
f .is_empty bool is_empty()
f .push push(value)
f .push_str push_str(s)
f .pop Option<T> pop()
f .insert insert(...)
f .remove remove(...)
f .get Option<&T> get(index)
f .get_mut Option<&mut T> get_mut(index)
f .contains bool contains(x)
f .contains_key bool contains_key(key)
f .entry entry(key)
f .or_insert or_insert(default)
f .iter iter()
f .iter_mut iter_mut()
f .into_iter into_iter()
f .filter filter(pred)
f .enumerate enumerate()
f .zip zip(other)
f .rev rev()
f .collect collect::<B>()
f .sum sum()
f .count usize count()
f .fold fold(init, f)
f .any bool any(pred)
f .all bool all(pred)
f .find find(pred)
f .position position(pred)
f .max max()
f .min min()
f .sort sort()
f .sort_by sort_by(cmp)
f .split split(pat)
f .trim &str trim()
f .lines lines()
f .chars chars()
f .parse parse::<T>()
f .starts_with bool starts_with(pat)
f .ends_with bool ends_with(pat)
f .replace String replace(from, to)
f .to_uppercase String to_uppercase()
f .to_lowercase String to_lowercase()
f .lock lock()
f .borrow borrow()
f .borrow_mut borrow_mut()
f .join join()
f .read_line read_line(&mut buf)
f .elapsed Duration elapsed()
"#;

const CSHARP: &str = r#"
m Console @System
f Console.WriteLine WriteLine(value)
f Console.Write Write(value)
f Console.ReadLine string ReadLine()
f Console.ReadKey ConsoleKeyInfo ReadKey()
f Console.Clear Clear()
m Math @System
f Math.Abs Abs(x)
f Math.Sqrt double Sqrt(x)
f Math.Pow double Pow(x, y)
f Math.Max Max(a, b)
f Math.Min Min(a, b)
f Math.Round Round(x)
f Math.Floor Floor(x)
c Math.PI
m File @System.IO
f File.ReadAllText string ReadAllText(path)
f File.WriteAllText WriteAllText(path, contents)
f File.ReadAllLines string[] ReadAllLines(path)
f File.Exists bool Exists(path)
m Directory @System.IO
f Directory.CreateDirectory CreateDirectory(path)
f Directory.GetFiles string[] GetFiles(path)
m Path @System.IO
f Path.Combine string Combine(params paths)
f int.Parse int Parse(s)
f int.TryParse bool TryParse(s, out int result)
f string.IsNullOrEmpty bool IsNullOrEmpty(s)
f string.Join string Join(sep, values)
f string.Format string Format(format, args)
T List @System.Collections.Generic
T Dictionary @System.Collections.Generic
T HashSet @System.Collections.Generic
T Queue @System.Collections.Generic
T Stack @System.Collections.Generic
t StringBuilder @System.Text
t DateTime @System
t TimeSpan @System
t Random @System
t Exception @System
T Task @System.Threading.Tasks
t Thread @System.Threading
f .Add Add(item)
f .Remove Remove(item)
f .Contains bool Contains(item)
f .Clear Clear()
v .Count int Count
v .Length int Length
f .ToString string ToString()
f .ToList List<T> ToList() @System.Linq
f .ToArray T[] ToArray() @System.Linq
f .Where Where(predicate) @System.Linq
f .Select Select(selector) @System.Linq
f .OrderBy OrderBy(key) @System.Linq
f .First First() @System.Linq
f .FirstOrDefault FirstOrDefault() @System.Linq
f .Any bool Any() @System.Linq
f .Sum Sum() @System.Linq
f .Split string[] Split(sep)
f .Trim string Trim()
f .ToUpper string ToUpper()
f .ToLower string ToLower()
f .Replace string Replace(a, b)
f .StartsWith bool StartsWith(s)
f .Substring string Substring(start, length)
f .Append Append(value)
f .TryGetValue bool TryGetValue(key, out value)
f .ContainsKey bool ContainsKey(key)
f .Next int Next(min, max)
"#;

const KOTLIN: &str = r#"
f println println(message)
f print print(message)
f readLine String? readLine()
f listOf List<T> listOf(vararg elements)
f mutableListOf MutableList<T> mutableListOf(vararg elements)
f mapOf Map<K, V> mapOf(vararg pairs)
f mutableMapOf MutableMap<K, V> mutableMapOf(vararg pairs)
f setOf Set<T> setOf(vararg elements)
f mutableSetOf mutableSetOf(vararg elements)
f arrayOf Array<T> arrayOf(vararg elements)
f require require(value)
f check check(value)
f error Nothing error(message)
f repeat repeat(times) { }
f maxOf maxOf(a, b)
f minOf minOf(a, b)
f lazy lazy { }
T List
T MutableList
T Map
T Set
T Pair
t String
t Int
t Long
t Double
t Boolean
t StringBuilder
f .map map { }
f .filter filter { }
f .forEach forEach { }
f .forEachIndexed forEachIndexed { i, x -> }
f .first first()
f .firstOrNull firstOrNull()
f .last last()
f .sum sum()
f .sorted sorted()
f .sortedBy sortedBy { }
f .reversed reversed()
f .joinToString joinToString(separator)
f .contains contains(x)
f .isEmpty isEmpty()
f .isNotEmpty isNotEmpty()
v .size size
f .add add(x)
f .remove remove(x)
f .let let { }
f .apply apply { }
f .also also { }
f .run run { }
f .toInt toInt()
f .toString toString()
f .split split(delim)
f .trim trim()
f .uppercase uppercase()
f .lowercase lowercase()
v .length length
"#;

const LUA: &str = r#"
f print print(...)
f type type(v)
f tostring tostring(v)
f tonumber tonumber(v)
f pairs pairs(t)
f ipairs ipairs(t)
f next next(t, k)
f select select(n, ...)
f error error(message)
f assert assert(v, message)
f pcall pcall(f, ...)
f require require(modname)
f setmetatable setmetatable(t, mt)
f getmetatable getmetatable(t)
m string
f string.format format(fmt, ...)
f string.sub sub(s, i, j)
f string.len len(s)
f string.upper upper(s)
f string.lower lower(s)
f string.find find(s, pattern)
f string.gsub gsub(s, pattern, repl)
f string.rep rep(s, n)
f string.byte byte(s)
f string.char char(...)
m table
f table.insert insert(t, value)
f table.remove remove(t, pos)
f table.concat concat(t, sep)
f table.sort sort(t, comp)
f table.unpack unpack(t)
m math
f math.floor floor(x)
f math.ceil ceil(x)
f math.abs abs(x)
f math.max max(...)
f math.min min(...)
f math.sqrt sqrt(x)
f math.random random(m, n)
f math.randomseed randomseed(x)
c math.pi
c math.huge
m io
f io.write write(...)
f io.read read(format)
f io.open open(filename, mode)
m os
f os.time time()
f os.clock clock()
f os.date date(format)
f os.exit exit(code)
"#;

const RUBY: &str = r#"
f puts puts(*objects)
f print print(*objects)
f p p(obj)
f gets gets
f require require(name)
f require_relative require_relative(path)
f attr_accessor attr_accessor(:name)
f attr_reader attr_reader(:name)
f raise raise(message)
f rand rand(max)
f sleep sleep(seconds)
f loop loop do end
t Array
t Hash
t String
t Integer
t File
t Struct
m Math
f Math.sqrt sqrt(x)
c Math::PI
f File.read read(path)
f File.write write(path, data)
f File.exist? exist?(path)
f .each each { |x| }
f .each_with_index each_with_index { |x, i| }
f .map map { |x| }
f .select select { |x| }
f .reject reject { |x| }
f .reduce reduce(init) { |acc, x| }
f .find find { |x| }
f .sort sort
f .sort_by sort_by { |x| }
f .include? include?(x)
f .empty? empty?
v .length length
v .size size
v .first first
v .last last
f .push push(x)
f .pop pop
f .join join(sep)
f .split split(sep)
f .strip strip
f .upcase upcase
f .downcase downcase
f .to_s to_s
f .to_i to_i
f .to_f to_f
f .to_a to_a
f .keys keys
f .values values
f .times times { |i| }
"#;

const PHP: &str = r#"
f echo echo $value
f print_r print_r($value)
f var_dump var_dump($value)
f strlen int strlen(string $s)
f str_replace str_replace($search, $replace, $subject)
f strpos strpos($haystack, $needle)
f substr substr($s, $start, $length)
f strtolower strtolower($s)
f strtoupper strtoupper($s)
f trim trim($s)
f explode array explode($sep, $s)
f implode string implode($sep, $array)
f sprintf sprintf($format, ...$values)
f count int count($array)
f array_push array_push($array, ...$values)
f array_pop array_pop($array)
f array_map array_map($callback, $array)
f array_filter array_filter($array, $callback)
f array_keys array_keys($array)
f array_values array_values($array)
f array_merge array_merge(...$arrays)
f in_array bool in_array($needle, $array)
f isset bool isset($var)
f empty bool empty($var)
f is_array bool is_array($v)
f is_numeric bool is_numeric($v)
f intval int intval($v)
f json_encode json_encode($value)
f json_decode json_decode($json, true)
f file_get_contents file_get_contents($filename)
f file_put_contents file_put_contents($filename, $data)
f file_exists bool file_exists($filename)
f date date($format)
f time int time()
f rand int rand($min, $max)
f round round($num)
f floor floor($num)
f ceil ceil($num)
f max max(...$values)
f min min(...$values)
f sort sort($array)
f usort usort($array, $callback)
f header header($header)
f session_start session_start()
f htmlspecialchars htmlspecialchars($s)
t PDO @PDO
t DateTime @DateTime
t Exception
"#;

const DART: &str = r#"
f print print(object)
T List
T Map
T Set
T Future
T Stream
t String
t int
t double
t bool
t DateTime
t Duration
t StringBuffer
f .add add(value)
f .addAll addAll(iterable)
f .remove remove(value)
f .contains contains(value)
f .map map((e) => )
f .where where((e) => )
f .forEach forEach((e) {})
f .toList toList()
f .join join(sep)
v .length length
v .isEmpty isEmpty
v .isNotEmpty isNotEmpty
v .first first
v .last last
f .split split(pattern)
f .trim trim()
f .toUpperCase toUpperCase()
f .toLowerCase toLowerCase()
f .toString toString()
f .then then((value) {})
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tables() {
        for l in ["c", "cpp", "python", "javascript", "typescript", "go", "rust", "csharp", "kotlin", "lua", "ruby", "php", "dart"] {
            assert!(entries(l).len() > 20, "{l}");
        }
        let c = entries("c");
        let p = c.iter().find(|e| e.name == "printf").unwrap();
        assert_eq!(p.import, "stdio.h");
        assert_eq!(p.qual, "");
        let py = entries("python");
        assert!(py.iter().any(|e| e.qual == "math" && e.name == "sqrt"));
        assert!(py.iter().any(|e| e.qual == "." && e.name == "append"));
        let cpp = entries("cpp");
        assert!(cpp.iter().any(|e| e.qual == "std" && e.name == "vector" && e.kind == 'T'));
        assert!(cpp.iter().any(|e| e.qual == "std::chrono::steady_clock" && e.name == "now"));
    }

    #[test]
    fn import_lines() {
        assert_eq!(import_line("c", "stdio.h").unwrap(), "#include <stdio.h>");
        assert_eq!(import_line("python", "math").unwrap(), "import math");
        assert_eq!(import_line("go", "fmt").unwrap(), "import \"fmt\"");
        assert_eq!(import_line("rust", "std::collections::HashMap").unwrap(), "use std::collections::HashMap;");
    }
}
