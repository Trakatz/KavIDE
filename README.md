# KavIDE

A lightweight Java IDE for Windows that looks and works like VS Code / VSCodium, without the bloat.
Java comes first, but it also handles C, C++, C#, Python, JavaScript/TypeScript, Rust, Go, Kotlin, Lua, Ruby, PHP and Dart.

* File explorer, settings, tabs and a command palette, like in VS Code
* Code completion (with auto-imports), live error checks, Run with one key
* Themes (default: Midnight Blue) and VS Code themes, many settings, your own shortcuts
* A built-in terminal (a bash-like shell) and a terminal mode (TUI) for keyboard-only use
* Fully portable: everything stays in its own folder and runs from a USB stick

## Get started

1. Download `KavIDE-vX.Y.Z-windows-x64.zip` from [Releases](https://github.com/Trakatz/KavIDE/releases) and unzip it anywhere, e.g. `Documents\KavIDE` or a USB stick.
2. Start `KavIDE.exe`. Windows may say "Windows protected your PC": click *More info* → *Run anyway*.
3. Install Java (and other languages if you want): press `Alt+P` and choose **Tools: Install Java & Language Tools**, or double-click `Install Tools.cmd`.

That's it. **No admin rights are needed.** Everything is downloaded next to `KavIDE.exe`:

| Folder | What's in it |
|---|---|
| `jdk/` | Java (Eclipse Temurin, latest LTS) |
| `tools/` | GCC, .NET, Python, Node.js + TypeScript, Rust, Go, Kotlin, Lua, Ruby, PHP, Dart, busybox (bash) |
| `data/` | Your settings, shortcuts and session |
| `themes/` | Your own themes |
| `Projects/` | Your projects |

Nothing is installed into Windows: no installer, no registry, no system PATH change.
To remove KavIDE, delete its folder.

### Install only some tools

In the terminal mode (TUI) type `:tools jdk python` (`Ctrl+P` instead of `:` while a file is open). Any names from the list below work.

Or run the script yourself. It is plain PowerShell, so it needs nothing but Windows 10/11:

```powershell
powershell -ExecutionPolicy Bypass -File get-tools.ps1 -Root C:\path\to\KavIDE jdk python node
```

`get-tools.ps1` is in the zip and in `assets/`. `python make-release-zip.py` builds the release zip.
Names: `jdk mingw python node go kotlin ruby php dart lua busybox dotnet rust`.
Without names it installs everything that is missing (about 4 GB). `-Force` reinstalls.

## Shortcuts

Most actions are on **Alt + a letter** that fits the action. `Alt+H` shows all of them.

| Key | Action |
|---|---|
| `Alt+P` | Command palette |
| `Ctrl+P` / `Alt+O` | Open a file |
| `F5` / `Alt+R` | Run the project |
| `Alt+X` | Stop |
| `Alt+T` | Terminal on/off |
| `Ctrl+Alt+N` | New project |
| `Alt+N` | New file |
| `Alt+W` | Close tab |
| `F12` / `Alt+D` | Go to definition |
| `Alt+C` | Change theme |
| `Alt+,` | Settings |
| `Alt+K` | Change shortcuts |
| `Alt+F` | Focus mode |
| `Alt+Shift+M` | Switch between window mode and terminal mode (TUI) |

The usual editor keys work too: `Ctrl+S`, `Ctrl+Z`, `Ctrl+F`, `Ctrl+/`, `Ctrl+Space`, `Alt+↑/↓` …

## Projects

*New Project* asks for a name and a language and creates `Projects\<name>` with a start file.
`F5` builds and runs it. The build and run commands are in the project's `kav.json` and can be changed.

Java projects use `src/` (or `src/main/java`), jars from `lib/` and build into `out/`.
A single `.java` file runs without a project.

## Themes

Press `Alt+C` to pick a theme. To make your own: *Preferences → Create Theme From Current* copies the active theme to `themes/`; edit the file and changes show up right away.
VS Code theme files (`colors` + `tokenColors`) can be dropped into `themes/` as they are.

## What's new

### v0.5.9
* Install Java and all language tools from inside KavIDE, without admin rights (`Alt+P` → *Tools: Install Java & Language Tools*).
* When no Java is found, KavIDE says how to get it.
* Fixed: the Run terminal disappeared as soon as the program ended. Now it stays and shows the exit code.
* The README is now in English.

Older versions and their notes: [Releases](https://github.com/Trakatz/KavIDE/releases).

## Build it yourself

```powershell
.\build.ps1
```

Needs Rust (`stable-x86_64-pc-windows-gnu`) and MinGW.
