import javax.tools.*;
import java.io.*;
import java.lang.reflect.*;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;

/**
 * Background helper of Kav IDE. Runs on the portable JDK and talks to the IDE over stdin/stdout.
 *
 * CHECK id / sourcepath / classpath / file / length / content  -> live diagnostics (in memory)
 * BUILD id / sourceroots / classpath / outdir                   -> compile project to outdir
 * INDEX id / outfile                                            -> dump JDK API for completion
 */
public class KavJavaService {
    static final JavaCompiler COMPILER = ToolProvider.getSystemJavaCompiler();
    static PrintStream out;

    public static void main(String[] args) throws Exception {
        out = new PrintStream(new FileOutputStream(FileDescriptor.out), true, StandardCharsets.UTF_8);
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
        out.println("READY " + System.getProperty("java.version"));
        String line;
        while ((line = in.readLine()) != null) {
            String[] h = line.trim().split(" ");
            if (h.length < 2) continue;
            String id = h[1];
            try {
                switch (h[0]) {
                    case "CHECK" -> {
                        String sp = in.readLine(), cp = in.readLine(), file = in.readLine();
                        int len = Integer.parseInt(in.readLine().trim());
                        char[] buf = new char[len];
                        int r = 0;
                        while (r < len) {
                            int n = in.read(buf, r, len - r);
                            if (n < 0) break;
                            r += n;
                        }
                        check(id, sp, cp, file, new String(buf, 0, r));
                    }
                    case "BUILD" -> build(id, in.readLine(), in.readLine(), in.readLine(), in.readLine());
                    case "INDEX" -> { index(in.readLine()); out.println("DONE " + id); }
                    case "QUIT" -> { return; }
                    default -> out.println("DONE " + id);
                }
            } catch (Throwable t) {
                out.println("DIAG " + id + " 1 fail");
                out.println("ERROR\t1\t1\t-1\t-1\t" + esc("Kav Java service: " + t));
            }
        }
    }

    static String esc(String s) {
        return s == null ? "" : s.replace("\\", "\\\\").replace("\r", "").replace("\n", "\\n").replace("\t", "    ");
    }

    static List<File> files(String list) {
        List<File> l = new ArrayList<>();
        if (list == null) return l;
        for (String p : list.split(File.pathSeparator)) if (!p.isBlank()) l.add(new File(p));
        return l;
    }

    /** Discards compiler output (class files) for live checks. */
    static class NullOutputManager extends ForwardingJavaFileManager<StandardJavaFileManager> {
        NullOutputManager(StandardJavaFileManager m) { super(m); }
        @Override
        public JavaFileObject getJavaFileForOutput(Location loc, String name, JavaFileObject.Kind kind, FileObject sibling) {
            return new SimpleJavaFileObject(URI.create("mem:///" + name.replace('.', '/') + kind.extension), kind) {
                @Override public OutputStream openOutputStream() { return OutputStream.nullOutputStream(); }
            };
        }
    }

    static void check(String id, String sp, String cp, String file, String content) throws Exception {
        DiagnosticCollector<JavaFileObject> dc = new DiagnosticCollector<>();
        StandardJavaFileManager std = COMPILER.getStandardFileManager(dc, Locale.ENGLISH, StandardCharsets.UTF_8);
        std.setLocation(StandardLocation.SOURCE_PATH, files(sp));
        std.setLocation(StandardLocation.CLASS_PATH, files(cp));
        File f = new File(file);
        URI uri = f.toURI();
        JavaFileObject src = new SimpleJavaFileObject(uri, JavaFileObject.Kind.SOURCE) {
            @Override public CharSequence getCharContent(boolean ignore) { return content; }
            @Override public boolean isNameCompatible(String simpleName, Kind kind) {
                String n = f.getName();
                return kind == Kind.SOURCE && n.equals(simpleName + ".java");
            }
        };
        List<String> opts = List.of("-proc:none", "-implicit:none", "-Xlint:unchecked,deprecation,removal", "-Xmaxerrs", "200", "-encoding", "UTF-8");
        JavaCompiler.CompilationTask task = COMPILER.getTask(null, new NullOutputManager(std), dc, opts, null, List.of(src));
        task.call();
        List<Diagnostic<? extends JavaFileObject>> mine = new ArrayList<>();
        for (Diagnostic<? extends JavaFileObject> d : dc.getDiagnostics()) {
            if (d.getSource() == null || d.getSource().toUri().equals(uri)) mine.add(d);
        }
        print(id, mine, true);
        std.close();
    }

    static void print(String id, List<Diagnostic<? extends JavaFileObject>> ds, boolean ok) {
        StringBuilder b = new StringBuilder();
        int n = 0;
        for (Diagnostic<? extends JavaFileObject> d : ds) {
            if (d.getKind() == Diagnostic.Kind.NOTE) continue;
            String path = d.getSource() == null ? "" : new File(d.getSource().toUri()).getPath();
            b.append(d.getKind() == Diagnostic.Kind.ERROR ? "ERROR" : "WARNING").append('\t')
             .append(d.getLineNumber()).append('\t').append(d.getColumnNumber()).append('\t')
             .append(d.getStartPosition()).append('\t').append(d.getEndPosition()).append('\t')
             .append(esc(d.getMessage(Locale.ENGLISH))).append('\t').append(path).append('\n');
            n++;
        }
        out.print("DIAG " + id + " " + n + " " + (ok ? "ok" : "fail") + "\n" + b);
        out.flush();
    }

    static void build(String id, String roots, String cp, String outDir, String extra) throws Exception {
        List<File> sources = new ArrayList<>();
        for (File r : files(roots)) {
            if (!r.isDirectory()) continue;
            try (var walk = Files.walk(r.toPath())) {
                walk.filter(p -> p.toString().endsWith(".java")).forEach(p -> sources.add(p.toFile()));
            }
        }
        Path outPath = Path.of(outDir);
        sources.removeIf(f -> f.toPath().toAbsolutePath().startsWith(outPath.toAbsolutePath()));
        Files.createDirectories(outPath);
        DiagnosticCollector<JavaFileObject> dc = new DiagnosticCollector<>();
        StandardJavaFileManager std = COMPILER.getStandardFileManager(dc, Locale.ENGLISH, StandardCharsets.UTF_8);
        std.setLocation(StandardLocation.CLASS_OUTPUT, List.of(outPath.toFile()));
        std.setLocation(StandardLocation.CLASS_PATH, files(cp));
        std.setLocation(StandardLocation.SOURCE_PATH, files(roots));
        List<String> opts = new ArrayList<>(List.of("-proc:none", "-Xmaxerrs", "500"));
        if (extra != null && !extra.isBlank()) opts.addAll(Arrays.asList(extra.trim().split("\\s+")));
        if (sources.isEmpty()) {
            out.println("DIAG " + id + " 1 fail");
            out.println("ERROR\t0\t0\t-1\t-1\tNo .java files found in the source folders.\t");
            return;
        }
        boolean ok = COMPILER.getTask(null, std, dc, opts, null, std.getJavaFileObjectsFromFiles(sources)).call();
        // copy resources (non-java files) next to the classes
        for (File r : files(roots)) {
            if (!r.isDirectory()) continue;
            try (var walk = Files.walk(r.toPath())) {
                for (Path p : (Iterable<Path>) walk::iterator) {
                    if (Files.isRegularFile(p) && !p.toString().endsWith(".java") && !p.toAbsolutePath().startsWith(outPath.toAbsolutePath())) {
                        String name = p.getFileName().toString();
                        if (name.endsWith(".properties") || name.endsWith(".png") || name.endsWith(".txt") || name.endsWith(".xml") || name.endsWith(".json") || name.endsWith(".fxml") || name.endsWith(".css")) {
                            Path t = outPath.resolve(r.toPath().relativize(p).toString());
                            Files.createDirectories(t.getParent());
                            Files.copy(p, t, StandardCopyOption.REPLACE_EXISTING);
                        }
                    }
                }
            }
        }
        print(id, dc.getDiagnostics(), ok);
        std.close();
    }

    // ------------------------------------------------------------------ JDK index

    static String simple(Type t) {
        String s = t.getTypeName().replace('$', '.');
        return s.replaceAll("(?<![\\w.])([a-z_][\\w]*\\.)+", "").replaceAll("\\b([A-Z][\\w]*\\.)(?=[A-Z])", "");
    }

    static void index(String outFile) throws Exception {
        try (PrintWriter w = new PrintWriter(new BufferedWriter(new OutputStreamWriter(new FileOutputStream(outFile), StandardCharsets.UTF_8)))) {
            FileSystem fs = FileSystems.getFileSystem(URI.create("jrt:/"));
            List<Module> mods = new ArrayList<>(ModuleLayer.boot().modules());
            mods.sort(Comparator.comparing(Module::getName));
            for (Module m : mods) {
                String mn = m.getName();
                if (!mn.startsWith("java.")) continue;
                Set<String> exported = new HashSet<>();
                for (var e : m.getDescriptor().exports()) if (!e.isQualified()) exported.add(e.source());
                Path root = fs.getPath("/modules", mn);
                List<String> names = new ArrayList<>();
                try (var walk = Files.walk(root)) {
                    walk.forEach(p -> {
                        String rel = root.relativize(p).toString();
                        if (!rel.endsWith(".class") || rel.endsWith("module-info.class")) return;
                        rel = rel.substring(0, rel.length() - 6).replace('/', '.');
                        int dot = rel.lastIndexOf('.');
                        String pkg = dot < 0 ? "" : rel.substring(0, dot);
                        if (!exported.contains(pkg)) return;
                        if (rel.matches(".*\\$\\d.*")) return;
                        names.add(rel);
                    });
                }
                Collections.sort(names);
                for (String n : names) {
                    Class<?> c;
                    try { c = Class.forName(n, false, ClassLoader.getSystemClassLoader()); } catch (Throwable t) { continue; }
                    if (!Modifier.isPublic(c.getModifiers())) continue;
                    try { dump(c, w); } catch (Throwable ignored) { }
                }
            }
        }
    }

    static void dump(Class<?> c, PrintWriter w) {
        String kind = c.isAnnotation() ? "annotation" : c.isInterface() ? "interface" : c.isEnum() ? "enum" : c.isRecord() ? "record" : "class";
        StringJoiner tp = new StringJoiner(",");
        for (TypeVariable<?> v : c.getTypeParameters()) tp.add(v.getName());
        StringJoiner sup = new StringJoiner(",");
        if (c.getSuperclass() != null) sup.add(c.getSuperclass().getName().replace('$', '.'));
        for (Class<?> i : c.getInterfaces()) sup.add(i.getName().replace('$', '.'));
        if (c.isInterface()) sup.add("java.lang.Object");
        w.println("C\t" + c.getName().replace('$', '.') + "\t" + kind + "\t" + tp + "\t" + sup + "\t" + (Modifier.isAbstract(c.getModifiers()) ? "a" : ""));
        Set<String> seen = new HashSet<>();
        for (Constructor<?> k : c.getConstructors()) {
            w.println("K\t" + params(k.getGenericParameterTypes(), k.isVarArgs(), k.getParameters()));
        }
        for (Method m : c.getDeclaredMethods()) {
            if (!Modifier.isPublic(m.getModifiers()) || m.isSynthetic() || m.isBridge()) continue;
            String p = params(m.getGenericParameterTypes(), m.isVarArgs(), m.getParameters());
            if (!seen.add(m.getName() + "(" + p)) continue;
            w.println("M\t" + m.getName() + "\t" + p + "\t" + simple(m.getGenericReturnType()) + "\t" + (Modifier.isStatic(m.getModifiers()) ? "s" : "") + "\t" + m.getParameterCount());
        }
        for (Field f : c.getDeclaredFields()) {
            if (!Modifier.isPublic(f.getModifiers()) || f.isSynthetic()) continue;
            w.println("F\t" + f.getName() + "\t" + simple(f.getGenericType()) + "\t" + (Modifier.isStatic(f.getModifiers()) ? "s" : ""));
        }
    }

    static String params(Type[] ts, boolean varargs, Parameter[] ps) {
        StringJoiner j = new StringJoiner(", ");
        for (int i = 0; i < ts.length; i++) {
            String s = simple(ts[i]);
            if (varargs && i == ts.length - 1 && s.endsWith("[]")) s = s.substring(0, s.length() - 2) + "...";
            String name = ps.length > i && ps[i].isNamePresent() ? ps[i].getName() : paramName(s, i);
            j.add(s + " " + name);
        }
        return j.toString();
    }

    /** JDK classes are compiled without parameter names; derive a readable one from the type. */
    static String paramName(String type, int i) {
        String t = type.replaceAll("<.*>", "").replace("[]", "s").replace("...", "s");
        if (t.length() == 1) return Character.toLowerCase(t.charAt(0)) + (i == 0 ? "" : String.valueOf(i));
        return switch (t) {
            case "int", "long", "short", "byte" -> i == 0 ? "i" : "i" + i;
            case "double", "float" -> i == 0 ? "d" : "d" + i;
            case "boolean" -> "b";
            case "char" -> "c";
            case "String" -> i == 0 ? "s" : "s" + i;
            case "Object" -> i == 0 ? "obj" : "obj" + i;
            default -> Character.toLowerCase(t.charAt(0)) + t.substring(1);
        };
    }
}
