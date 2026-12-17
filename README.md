<div align="center">

# ☕ KavIDE

**A lightweight Java IDE for Windows. It feels like VS Code, without the bloat.**

Portable · No admin rights · Starts in a blink · Midnight Blue by default

[**⬇ Download the latest release**](https://github.com/Trakatz/KavIDE/releases/latest)

<img src="docs/screenshot-gui.png" alt="KavIDE with a Java project and the built-in terminal" width="860">

</div>

---

## ✨ Features

|   |   |
|---|---|
| 🧭 **Feels like VS Code** | File explorer, tabs, command palette, settings, outline |
| 💡 **Smart completion** | Java completion with auto-imports, live error checks |
| ▶️ **One-key run** | `F5` builds and runs your project, output in the built-in terminal |
| 🎨 **Make it yours** | Themes (VS Code themes work too), fonts, layout, your own shortcuts |
| 🖥️ **Two apps in one** | `KavIDE.exe` for the window, `KavIDE-TUI.exe` for a keyboard-only terminal look |
| 🌍 **Many languages** | Java first, plus C, C++, C#, Python, JS/TS, Rust, Go, Kotlin, Lua, Ruby, PHP, Dart |
| 💾 **Fully portable** | Lives in one folder, runs from a USB stick, changes nothing in Windows |

<table>
<tr>
<td width="50%"><img src="docs/screenshot-completion.png" alt="Code completion"></td>
<td width="50%"><img src="docs/screenshot-tui.png" alt="Terminal mode (TUI)"></td>
</tr>
<tr>
<td align="center"><sub>Code completion</sub></td>
<td align="center"><sub>Terminal mode: <code>KavIDE-TUI.exe</code></sub></td>
</tr>
</table>

## 🚀 Get started

1. **Download** `KavIDE-vX.Y.Z-windows-x64.zip` from [Releases](https://github.com/Trakatz/KavIDE/releases/latest).
2. **Unzip** it anywhere: `Documents`, the Desktop or a USB stick.
3. **Start** `KavIDE.exe` (window) or `KavIDE-TUI.exe` (terminal mode).
   If Windows says *"Windows protected your PC"*, click *More info* → *Run anyway*.
4. **Install Java**: press `Alt+P` → **Tools: Install Java & Language Tools**,
   or double-click `Install Tools.cmd` in the folder.

> [!NOTE]
> **No admin rights needed.** Java and the languages are downloaded into the KavIDE folder.
> No installer, no registry, no system PATH change. To remove KavIDE, delete its folder.

<details>
<summary><b>Install only some languages</b></summary>

<br>

* In the terminal mode: `:tools jdk python` (`Ctrl+P` instead of `:` while a file is open)
* Or: `"Install Tools.cmd" jdk python node`

Names: `jdk` `mingw` `python` `node` `go` `kotlin` `ruby` `php` `dart` `lua` `busybox` `dotnet` `rust`.
Without names everything missing is installed (about 4 GB). Add `-Force` to reinstall.

</details>

<details>
<summary><b>What goes where</b></summary>

<br>

| Folder | Content |
|---|---|
| `jdk/` | Java (Eclipse Temurin, latest LTS) |
| `tools/` | GCC, .NET, Python, Node.js + TypeScript, Rust, Go, Kotlin, Lua, Ruby, PHP, Dart, bash |
| `Projects/` | Your projects |
| `data/` | Settings, shortcuts, session |
| `themes/` | Your own themes |

</details>

## ⌨️ Shortcuts

Most actions sit on **Alt + a letter** that fits. `Alt+H` lists them all, `Alt+K` changes them.

| Key | Action | | Key | Action |
|---|---|---|---|---|
| `Alt+P` | Command palette | | `F5` | Run project |
| `Ctrl+P` | Open file | | `Alt+X` | Stop |
| `Ctrl+Alt+N` | New project | | `Alt+T` | Terminal |
| `Alt+N` | New file | | `F12` | Go to definition |
| `Alt+C` | Theme | | `Alt+F` | Focus mode |
| `Alt+,` | Settings | | `Alt+Shift+M` | Window ⇄ terminal mode |

The usual editor keys work too: `Ctrl+S`, `Ctrl+Z`, `Ctrl+F`, `Ctrl+/`, `Ctrl+Space` …

## 📁 Projects

**New Project** asks for a name and a language and creates `Projects\<name>` with a start file.
`F5` builds and runs it. The commands are in the project's `kav.json` if you want to change them.

Java projects use `src/` (or `src/main/java`) and jars from `lib/`. A single `.java` file runs without a project.

## 🎨 Themes

`Alt+C` switches the theme. *Preferences → Create Theme From Current* copies the active one to `themes/`: edit the file and see changes right away.
VS Code theme files can be dropped into `themes/` as they are.

## 🆕 What's new in v0.6.0

* **Two programs:** `KavIDE.exe` opens the window, `KavIDE-TUI.exe` the terminal mode.
* The terminal's buttons (new, clear, kill, maximize, close) are clickable again. Only the free part of its title bar moves it.
* Run works before the tools are installed: it no longer sends bash keys to PowerShell.
* New README with screenshots.

All versions and their notes: [Releases](https://github.com/Trakatz/KavIDE/releases).

## 🔧 Build it yourself

```powershell
.\build.ps1
```

Needs Rust (`stable-x86_64-pc-windows-gnu`) and MinGW. `python make-release-zip.py` builds the release zip.
