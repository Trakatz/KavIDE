# Kav IDE

Leichtgewichtige, Java-fokussierte IDE in Rust (egui), im Stil von VS Codium.

## Starten

`KavIDE.exe` doppelklicken. Alles ist portabel und liegt neben der exe:

| Ordner/Datei | Inhalt |
|---|---|
| `jdk/` | Portables JDK 25 (wird für Compile, Run, Diagnosen und Completion benutzt) |
| `data/settings.json` | Einstellungen (wie VS Code, mit Kommentaren) |
| `data/keybindings.json` | Eigene Tastenkürzel (am einfachsten über `Alt+K` → Controls) |
| `data/usage.json` | Wie oft welcher Befehl benutzt wurde (sortiert das Cheatsheet) |
| `data/state.json` | Sitzung (offener Ordner, Tabs, Fenstergröße) |
| `themes/` | Eigene Themes (`*.json`, VS Code-Theme-Format wird verstanden) |

## Wichtige Tastenkürzel

Fast alles liegt auf **Alt + Buchstabe** – der Buchstabe passt zur Aktion (R = Run, T = Terminal, F = Fokus …).

| Taste | Aktion |
|---|---|
| `Alt+P` | Command Palette |
| `Alt+O` / `Ctrl+P` | Datei öffnen (Quick Open) |
| `Alt+R` / `F5` | Run (baut das Projekt und startet die main-Klasse) |
| `Alt+Shift+R` | Aktive Datei ausführen (auch Python, JS, … über `run.executorMap`) |
| `Alt+Shift+B` | Build |
| `Alt+X` | Stop |
| `Alt+T` | Shell ein-/ausblenden |
| `Alt+Shift+T` | Weitere Shell |
| `Alt+M` | Shell maximieren |
| `Alt+F` | Fokus-Modus (oder Button „Exit focus“ oben rechts) |
| `Alt+1` … `Alt+4` | Explorer / Suche / Run / Designer |
| `Alt+B` | Seitenleiste ein-/ausblenden |
| `Alt+N` | Neue Datei |
| `Alt+W` / `Alt+U` | Tab schließen / wieder öffnen |
| `Alt+←/→` | Vorheriger / nächster Tab |
| `Alt+G` | Gehe zu Zeile (`Alt+Shift+G`: Symbol) |
| `Alt+D` / `F12` | Gehe zu Definition |
| `Alt+E` | Probleme |
| `Alt+C` | Theme wählen (`Alt+Shift+←/→`: vorheriges/nächstes) |
| `Alt+L` | Statusleisten-Stil wechseln |
| `Alt+H` / `F1` | Cheatsheet (meistbenutzte Shortcuts oben) |
| `Alt+K` | **Controls** – Shortcuts ändern |
| `Alt+,` | Einstellungen |
| `Alt+S` | Alles speichern (`Ctrl+S` speichert die Datei) |
| `Ctrl+Mausrad` | Zoom: Editor, Shell oder ganzes Fenster, je nachdem, was unter der Maus ist |

Normale Editor-Tasten (`Ctrl+S`, `Ctrl+F`, `Ctrl+Z`, `Ctrl+/`, `Ctrl+Space`, `Alt+↑/↓` Zeile verschieben …) bleiben wie gewohnt.

**Shortcuts ändern wie in einem Spiel:** `Alt+K` → auf die Taste neben der Aktion klicken → neue Kombination drücken. `Backspace` = kein Shortcut, `Esc` = abbrechen, der Pfeil-Button setzt auf Standard zurück. Gespeichert wird in `data/keybindings.json`.

## Neu in v0.5.8 – Strg+E schaltet um

* **TUI:** `Ctrl+E` öffnet den Datei-Explorer und schließt ihn beim zweiten Drücken wieder, zurück zur offenen Datei an dieselbe Stelle.
* Der Cursor springt beim Wechsel zum Explorer (`Ctrl+E`) oder beim Schließen (`Ctrl+W`) nicht mehr ein Zeichen nach links.

## Neu in v0.5.7 – offenes Projekt umbenennen

* **Umbenennen trotz offenem Terminal:** Ein Projekt- oder Ordnername ließ sich nicht ändern, solange ein Terminal darin lief (Windows-Fehler 32, „von einem anderen Prozess verwendet“). Jetzt beendet KavIDE Terminals in diesem Ordner vorher, wie schon beim Löschen, und sagt Bescheid. Gilt im GUI-Explorer und im TUI.
* **Alles zieht mit:** Wird das gerade offene Projekt umbenannt, zeigen Explorer, offene Tabs, Titelleiste, zuletzt geöffnete Projekte und Dateien sowie die gespeicherte Sitzung sofort auf den neuen Namen.

## Neu in v0.5.6 – TUI ohne Vim-Modi, Tab-Einrückung, saubere Schrift

* **TUI schreibt sofort:** Der Terminal-Modus ist jetzt immer im Schreibmodus (unten steht `EDIT`), wie ein normaler Editor. Kein Normal/Insert mehr, kein Block-Cursor, Esc schließt nur Vorschläge und Markierung.
  * Maus: Klick setzt den Cursor, Ziehen markiert, Doppelklick markiert ein Wort. Tippen ersetzt die Markierung.
  * Tasten: `Ctrl+S` speichern, `Ctrl+Z` / `Ctrl+Y` rückgängig / wiederholen (wortweise), `Ctrl+F` suchen, `Ctrl+G` nächster Treffer, `Ctrl+P` Befehlszeile (z. B. `q!`, `format`), `Ctrl+W` schließen, `Ctrl+E` Dateien.
  * Wer die Vim-Bedienung zurück will: Einstellung `tui.vimMode` einschalten.

* **Backspace löscht eine ganze Einrückung:** Leerzeichen, die mit Tab eingefügt wurden, verhalten sich wie ein Tab. Ein Backspace springt zurück zum vorigen Tab-Stopp (bei Tab-Größe 4 also 4 Leerzeichen auf einmal), im GUI und im TUI. Ein einzelnes Leerzeichen löscht Backspace weiter normal.
* **Schrift im TUI:** Zwischen verschieden gefärbten Wörtern (z. B. `ArrayList<>`, `StringBuilder row`) entstanden kleine Lücken. Jetzt sitzt jedes Zeichen exakt in seiner Zelle, wie in einem echten Terminal.

## Neu in v0.5.5 – Umlaute im Terminal, bessere Vervollständigung

* **Umlaute und Sonderzeichen in kavsh:** Programme, die `ä ö ü`, `■` oder `·` ausgeben (Java, Python, echo …), erscheinen jetzt richtig statt als Zeichensalat. kavsh stellt die Konsole beim Start auf UTF-8 (Codepage 65001).
* **Autovervollständigung:** Bei Methoden mit mehreren Varianten (z. B. `println()` / `println(String)`) landet der Cursor zwischen den Klammern, wie in VS Code.
* Für Entwickler: Der Selbsttest kann jetzt Videos aufnehmen (`rec:datei.mp4` … `stoprec`, braucht ffmpeg über `KAV_FFMPEG`). Damit ist das Vorstellungsvideo in `dist/` entstanden.

## Portable Version (dist/)

`dist/KavIDE-v<version>-windows-x64.zip` ist die neueste Version komplett portabel: KavIDE.exe, JDK und alle Sprachen (Java, C/C++, C#, Python, JS/TS, Rust, Go, Kotlin, Lua, Ruby, PHP, Dart, kavsh).

1. ZIP auf den USB-Stick (oder irgendwohin) entpacken.
2. Im entpackten Ordner `KavIDE.exe` starten. Es muss nichts installiert werden, läuft auf Windows 10 und 11 (64 Bit).
3. Deine Projekte landen in `Projects/` neben der Exe, die Einstellungen in `data/`.

Neu bauen: `python make-dist.py` (nimmt die KavIDE.exe aus dem Hauptordner und ersetzt das alte ZIP).

In `dist/` liegt auch `KavIDE-Vorstellung.mp4`, ein knapp zweiminütiges Vorstellungsvideo.

## Neu in v0.5.4 – Fokus mit Alt+Pfeiltasten (TUI)

* **Alt+← ↑ → ↓** bewegt den Fokus in diese Richtung zwischen Dateibaum, Editor und Terminal. Das Terminal bleibt dabei offen.
  * Terminal unten: Alt+↓ ins Terminal, Alt+↑ zurück in den Editor.
  * Terminal rechts: Alt+→ ins Terminal, Alt+← zurück.
  * Dateibaum: Alt+← vom Editor in den Baum, Alt+→ zurück.
  * Liegt in der Richtung nichts, wechselt Alt+←/→ wie bisher die Datei (Tab).
* Alt+T öffnet und versteckt das Terminal weiterhin. In der Hilfe (Alt+H) stehen die neuen Tasten.

## Neu in v0.5.3 – Terminal verschiebbar, exit, Scrollen

* **Terminal rechts oder unten:** Zieh das Terminal an seiner oberen Leiste. Lässt du es im rechten Teil des Fensters los, dockt es rechts an, sonst unten.
  * GUI: Eine Vorschau zeigt beim Ziehen, wo es landet. Die Größe änderst du am oberen Rand (unten angedockt) oder am linken Rand (rechts angedockt).
  * TUI: Leiste hoch/runter ziehen ändert die Höhe. Nach rechts ziehen dockt rechts an, dort ändert Ziehen die Breite.
  * Per Tastatur: **Alt+Shift+P** oder der Befehl „Terminal: Move Right / Bottom“. Die Position wird gespeichert.
* **`exit` schließt das Terminal.** Beim nächsten Alt+T / Ctrl+` startet ein neues.
* **Scrollen:** Mausrad über dem Terminal oder **Shift+Bild↑ / Shift+Bild↓**, jetzt auch in der TUI. Oben steht, wie weit du zurück bist. Tippen springt wieder ganz nach unten.
* Behoben: Weit zurückscrollen (mehr als eine Terminalhöhe) ließ KavIDE abstürzen (Terminal-Bibliothek vt100 auf 0.16 aktualisiert).
* Behoben: In der TUI ohne offene Datei sprang Alt+T zum Dateibildschirm statt das Terminal zu zeigen.

## Neu in v0.5.2 – kavsh: build, run, clean

* **Neue Shell-Befehle in kavsh** (funktionieren in jedem Unterordner eines Projekts):

| Befehl | macht |
|---|---|
| `build` | baut das Projekt nach `build/` (Java: `javac` → `build/classes`, sonst der `build`-Befehl aus `kav.json`) |
| `run [args]` | baut und startet das Projekt, Argumente gehen an dein Programm |
| `run <datei> [args]` | startet genau diese Datei: `.java .py .c .cpp .rs .go .js .ts .kt .lua .rb .php .dart .sh .ps1 .html` |
| `clean` | löscht `build/` |
| `open [pfad]` | öffnet in Windows (Ordner, HTML, Bild …), auch `xdg-open` |
| `help` | zeigt alle kavsh-Befehle |

  * Programme laufen direkt in der Shell, also funktionieren Eingaben (`Scanner`, `input()`), Farben und Ctrl+C.
  * `run` wechselt dabei nicht deinen Ordner.
  * Java: `run` startet die Klasse `Main` (oder die erste mit `main()`), `run src/Foo.java` genau diese Klasse.
* **Mehr Linux:** `~` und `cd` ohne Ziel führen in deinen Benutzerordner (`$HOME`). Dazu `PS2`, und beim Start zeigt eine Zeile, dass `help` die Befehle zeigt.
* Projekte, deren `kav.json` keine `build`/`run`-Befehle enthält, nutzen jetzt die Standardbefehle ihrer Sprache (auch bei Alt+R im Editor).

## Neu in v0.5.1 – kavsh: eigene bash-artige Shell mit eigenem Prompt

* **Das Terminal ist jetzt kavsh** statt PowerShell, eine bash-artige Shell (busybox-w32 aus `tools/busybox`).
  * Mehr als 100 Unix-Befehle sind eingebaut: `ls`, `ll`, `grep`, `sed`, `awk`, `find`, `less`, `vi`, `tar`, `wget`, Pipes, `&&` usw.
  * Pfade wie unter Linux: `cd ../src`, `/c/Users/...`.
  * Verlauf (Pfeil hoch), Tab-Vervollständigung, Aliase (`ll`, `la`, `..`, `cls`).
* **Eigener Prompt im starship-Stil**, kein echtes starship:
  ```
  📂 Snake/src on  main via ☕ java 25.0.1 ✘ 1
  ❯
  ```
  * Er zeigt den Ordner ab dem Projekt, den Git-Branch, die Sprache des Projekts mit Version in der Sprachfarbe und den Exit-Code bei Fehlern.
  * Der Pfeil `❯` ist grün, nach einem Fehler rot.
  * Der Prompt kommt von `KavIDE.exe --prompt`. Werkzeug-Versionen werden zwischengespeichert, damit er schnell bleibt.
* **Anpassen:**
  * `data/kavsh/prompt.json`: Module und Reihenfolge, Symbole, Farben (auch `#rrggbb`), Ordnertiefe, Uhrzeit an/aus.
  * `data/kavsh/kavshrc.sh`: eigene Aliase, Exports und Funktionen, wie `~/.bashrc`.
  * Einstellung `terminal.integrated.shell`: wieder `powershell.exe`, `cmd.exe` usw.
* Run/Build-Befehle tippt KavIDE in kavsh mit `/` statt `\`. Alle Projektvorlagen habe ich so getestet: Projekt anlegen, Alt+R, „Hello from …“ erscheint.
* **Schutz für Binärdateien:** Öffnest du z. B. eine `.exe` oder `.dll`, ist sie jetzt schreibgeschützt. Man kann darin nichts tippen, und Speichern (auch „Alles speichern“ vor Run) überschreibt sie nie. Vorher konnte das die Datei zerstören.
* **C#:** Neue Projekte zielen auf das .NET, das wirklich da ist (`net10.0` beim mitgelieferten SDK), statt fest `net8.0`.
* **Tools:**
  * `pip`/`pip3` funktionieren jetzt portabel (`tools/python/pip.cmd`).
  * `kotlinc` läuft in kavsh.
  * `fetch-tools.py` lädt `tools/` neu bzw. aktualisiert es (`python fetch-tools.py`, oder nur einzelne: `python fetch-tools.py node rust`).

## Neu in v0.5.0 – komplett portabel (USB-Stick)

KavIDE läuft jetzt von einem USB-Stick auf **Windows 10 und 11**, ohne dass auf dem PC etwas installiert sein muss.

**Mitgeliefert im Ordner `tools/`** (offizielle portable Pakete, ca. 4,1 GB):

| Sprache | Paket |
|---|---|
| Java | `jdk/` (wie bisher) |
| C / C++ | GCC 16.2 (WinLibs MinGW-w64, msvcrt – läuft auf jedem Windows) |
| C# | .NET SDK 10 (LTS) |
| Python | Python 3.15 mit pip |
| JavaScript / TypeScript | Node.js 26 LTS + TypeScript (`tsc`) |
| Rust | rustup + Rust stable (windows-gnu, mit rustfmt) |
| Go | Go 1.27 |
| Kotlin | Kotlin-Compiler 2.5 (nutzt das mitgelieferte JDK) |
| Lua | Lua 5.5 |
| Ruby | RubyInstaller 4.0 |
| PHP | PHP 8.6 (mit den nötigen VC++-Runtime-DLLs daneben) |
| Dart | Dart SDK 3.14 |
| Shell | bash/sh über busybox-w32 |

**So funktioniert es**
* Beim Start setzt KavIDE `jdk/bin` und alle `tools/*/bin`-Ordner vorne in seinen PATH. Außerdem setzt es `JAVA_HOME`, `RUSTUP_HOME`, `CARGO_HOME`, `DOTNET_ROOT` und `PHPRC`.
* Bauen, Ausführen, das eingebaute Terminal und die „✓ gcc / needs …“-Anzeige nutzen damit automatisch die mitgelieferten Tools.
* Der PATH von Windows selbst wird nicht verändert.
* Abschalten geht über die Einstellung `tools.portable`. Ein anderer Tools-Ordner geht mit der Umgebungsvariable `KAV_TOOLS`.
* Die Sitzung (offener Ordner, Tabs, zuletzt benutzt) speichert Pfade im KavIDE-Ordner jetzt relativ, z. B. `Projects\MyApp`. Auf dem Stick stimmt deshalb alles, egal ob er `E:` oder `F:` heißt.
* TypeScript-Projekte bauen mit `tsc -p .` und brauchen kein Internet mehr.

**Auf den Stick kopieren**
```powershell
powershell -ExecutionPolicy Bypass -File make-usb.ps1 E:\KavIDE
```
Das Skript kopiert nur `KavIDE.exe`, `jdk`, `tools`, `data`, `themes`, `Projects` und `README.md`. `target/` (Build-Dateien), `src/` und `versions/` braucht der Stick nicht.

**Gut zu wissen**
* Die Oberfläche braucht OpenGL. Auf normalen PCs ist das immer da. In manchen virtuellen Maschinen ohne Grafiktreiber kann das GUI fehlen, das TUI läuft trotzdem.
* Caches wie Cargo-Crates, NuGet- und Go-Module landen auf dem jeweiligen PC im Benutzerordner, nicht auf dem Stick.

## Neu in v0.4.8

* **`Space e` schaltet den Tree um**, wie bei nvim-tree:
  * Ist der Tree offen und hat den Fokus, geht er zu. Sonst geht er auf und bekommt den Fokus.
  * Im Tree ist `Space` jetzt die Leader-Taste. `Space e`, `Space f` und `Space t` funktionieren also auch von dort.
  * Ordner klappst du mit `Enter`, `l`, `d` oder `→` auf.
* **`q` im Tree** schließt ihn.

## Neu in v0.4.7

* **Löschen klappt, auch wenn ein Terminal im Ordner sitzt:**
  * Windows sperrt einen Ordner, solange ein Programm darin arbeitet, z. B. das eingebaute Terminal, das im Projektordner gestartet wurde.
  * Vor dem Löschen werden Terminals, die in diesem Ordner gestartet wurden, jetzt beendet.
  * Klappt es trotzdem nicht, steht im TUI der echte Grund samt Tipp statt nur „Could not delete“.
* Im TUI-Explorer heißt der Projects-Ordner jetzt einfach `Projects` statt mit vollem `C:/…`-Pfad.

## Neu in v0.4.6

* **TUI zeigt keine Windows-Pfade mehr:**
  * Oben steht nur der Projektname (z. B. `MyApp`) statt `C:\...\Projects\MyApp`.
  * Der Explorer-Titel beginnt beim Projekt: `MyApp/src/game`. Das gilt auch für den Pfad im Dialog „Neue Datei“.
  * Ordner außerhalb von `Projects` werden mit `/` angezeigt.

## Neu in v0.4.5

* **`:mv` rechnet wie eine Linux-Shell:** Relative Pfade (`MainCopy.java`, `./Test/`, `../x`) starten im aktuellen Ordner. Das ist im Dateibildschirm der angezeigte Ordner und im Editor der Ordner der offenen Datei.
  * `/…` und `~/…` starten im Projektordner.
  * Beispiel: In `src` reicht `:mv MainCopy.java Test/`.
  * Die Bestätigung zeigt Pfade ab dem Projekt, z. B. `~/src/MainCopy.java → ~/src/Test/MainCopy.java`.

## Neu in v0.4.4

* **`:mv` im TUI:** verschiebt oder benennt um, mit Linux-Pfaden ab dem Projektordner:
  * `:mv ./src/Main.java ./src/game/` verschiebt die Datei in einen Ordner. Endet das Ziel auf `/` oder ist es ein vorhandener Ordner, kommt die Datei dort hinein.
  * `:mv ./src/Util.java ./src/game/util/Helper.java` verschiebt und benennt gleichzeitig um. Fehlende Ordner werden angelegt.
  * `src/…`, `./src/…` und `/src/…` meinen alle `<Projekt>/src/…`. `~` ist der Projektordner, `..` geht eine Ebene hoch, aber nie aus dem Projekt hinaus.
  * Windows-Pfade (`C:\…`, Backslashes) werden abgelehnt, mit einem Hinweis.
  * `:mv <ziel>` verschiebt die gerade offene Datei. `:mv!` überschreibt eine vorhandene Datei. Pfade mit Leerzeichen setzt du in Anführungszeichen.
  * `Tab` vervollständigt Pfade.
  * Bei Java-Dateien passen sich die `package`-Zeile und der Klassenname automatisch an.
  * Offene Tabs ziehen mit.
* `:` auf der TUI-Startseite öffnet die Befehlszeile jetzt auch, wenn keine Datei offen ist.

## Neu in v0.4.3

* **Aufgeräumte Startseite:**
  * Die Kopfzeile ist schlank. Die vier Aktionen (New Project, Open Project, Open Folder, Open File) sind eine Reihe Buttons statt großer Kacheln.
  * Die Projektliste ist eine schlichte Liste mit einer Zeile pro Projekt: Icon, Name, Sprache und Alter.
  * Beim Überfahren erscheinen nur noch drei Aktionen: Bearbeiten/Umbenennen, im Explorer zeigen, Löschen. Alles andere steht im Rechtsklick-Menü.
  * Das Filterfeld erscheint erst ab 6 Projekten, „Recent folders“ nur, wenn es welche gibt.
  * Theme, Settings, Controls und Terminal Mode sind eine Link-Zeile unten, daneben „Show at startup“.
* **Drag & Drop (GUI):**
  * Im Explorer ziehst du Dateien und Ordner mit der Maus in einen anderen Ordner. Der Zielordner wird markiert, und die Datei folgt der Maus. Offene Tabs ziehen mit um.
  * Dateien aus dem Windows-Explorer, die du auf den KavIDE-Explorer ziehst, werden in den Zielordner kopiert.
  * Ziehst du sie irgendwo anders ins Fenster, werden sie geöffnet. Ein Ordner wird dabei als Workspace geöffnet.
* **Ctrl+Z / Ctrl+Y:**
  * Rückgängig und Wiederherstellen im Editor; `Ctrl+Shift+Z` geht für Wiederherstellen auch. Schnell Getipptes zählt als ein Schritt, eine neue Zeile oder eine Pause beginnt einen neuen. Einfügen und Befehle (Zeile löschen, Formatieren usw.) sind je ein eigener Schritt.
  * Auch Edit → Undo/Redo im Menü funktioniert.
  * Im Explorer macht Ctrl+Z das letzte Verschieben oder Umbenennen rückgängig.

## Neu in v0.4.2

* **Keine Ordner-Vorgaben mehr beim Anlegen:**
  * Ein neues Projekt enthält nur noch die Startdatei (z. B. `src/Main.java`), `kav.json`, `README.md`, `.gitignore` und die Dateien, die die Sprache braucht (z. B. `Cargo.toml`, `go.mod`).
  * Welche Ordner du sonst brauchst, legst du selbst im Explorer an.
  * Der Ordner `build` entsteht erst, wenn du das Projekt zum ersten Mal baust.
* Die Ordner-Checkboxen im New-Project-Dialog (GUI und TUI) und die Einstellung `projects.folders` sind entfernt.

## Neu in v0.4.1

* **Neue Startseite (Hauptmenü):** Kommt jetzt bei jedem Start. Abschalten lässt sie sich unten auf der Seite oder mit `workbench.startupEditor`.
  * Oben gibt es große Kacheln für New Project, Open Project, Open Folder und Open File.
  * Darunter stehen alle Projekte aus `Projects` mit Sprache, Pfad und letzter Änderung. Mit dem Filterfeld suchst du darin.
  * Ein Klick öffnet das Projekt samt Startdatei.
  * Beim Überfahren erscheinen Buttons: Öffnen, Umbenennen, Einstellungen, Im Explorer zeigen, Löschen. Rechtsklick öffnet dasselbe als Menü.
* **Projekt bearbeiten:**
  * Der Name benennt den Ordner um. Offene Dateien bleiben dabei offen.
  * Außerdem lassen sich Sprache, Build- und Run-Befehl sowie „Run baut selbst“ ändern. Gespeichert wird in `kav.json`.
* **Projekt löschen:** Nach einer Rückfrage wandert der ganze Ordner in den Papierkorb. Ist das Projekt gerade offen, wird es vorher geschlossen.
* **Ordner beim Anlegen auswählen:**
  * Im New-Project-Dialog wählst du per Checkbox, welche Ordner mit angelegt werden. Zur Wahl stehen src, build, resources, lib, tests, docs, tmp, logs, saves und db, dazu assets, scripts, config und data sowie sprachspezifische Ordner wie `include` bei C/C++.
  * „All“ / „None“ setzt alle Haken auf einmal. Der Ordner mit der Startdatei wird immer angelegt.
  * Die Auswahl wird für das nächste Projekt gemerkt (`projects.folders`).
* **TUI-Modus:**
  * Die Startseite hat links das Menü und rechts die Projektliste. `Tab` wechselt zwischen beiden.
  * In der Projektliste: `Enter` öffnet, `p` legt neu an, `r`/`F2` benennt um, `e` bearbeitet, `x`/`Entf` löscht, `/` filtert, `o` zeigt im Explorer.
  * Im New-Project-Popup gibt es ein drittes Feld mit Ordner-Checkboxen. Pfeile bewegen, `Leertaste` setzt den Haken, `*` setzt alle oder keinen.

## Neu in v0.4.0

* **Neue Projekte mit Name und Sprache:**
  * `Ctrl+Alt+N` oder „New Project“ auf der Startseite, in der Sidebar oder im Menü öffnet den Dialog.
  * Die Sprache wählst du in einem Dropdown, in dem du suchen kannst (z. B. `c`, `py`, `rust`). Daneben steht, ob der Compiler bzw. Interpreter gefunden wurde (✓ gcc) oder fehlt (needs node).
  * Das Projekt landet in `Projects\<Name>` neben der IDE und bekommt gleich die Ordner `src`, `build`, `resources`, `lib`, `tests`, `docs`, `tmp`, `logs`, `saves` und `db`. Dazu kommen eine Startdatei, `README.md`, `.gitignore` und `kav.json`.
  * Sprachen: Java, C, C++, C#, Python, JavaScript, TypeScript, Rust, Go, Kotlin, Lua, Ruby, PHP, Dart, Web (HTML/CSS/JS), PowerShell und Shell.
* **Projekte öffnen:** `Ctrl+Alt+O` / „Open Project“ listet alle Projekte aus `Projects` zum Filtern. „Open Folder“ startet ebenfalls dort.
* **Build-Tools:**
  * `F5` baut und startet das Projekt, `Ctrl+Shift+B` baut nur.
  * Die Befehle stehen in `kav.json` (`build`, `run`) und lassen sich frei ändern. `$name`, `$root` und `$sources` (alle Quelldateien) werden ersetzt.
  * C baut zum Beispiel mit `gcc … $sources -o build\<Name>.exe`.
* **Vervollständigung für andere Sprachen:**
  * Standardbibliotheken für C, C++, Python, JavaScript/TypeScript, Go, Rust, C#, Kotlin, Lua, Ruby, PHP und Dart, jeweils mit Signatur.
  * Nach `math.`, `std::`, `os.path.`, `fmt.` usw. erscheinen die passenden Member, nach `liste.` die gängigen Methoden.
  * Der Import kommt automatisch dazu: `malloc` → `#include <stdlib.h>`, `math.sqrt` → `import math`, `fmt.Println` → `"fmt"` im Import-Block, `HashMap` → `use std::collections::HashMap;`.
* **Alles auch im TUI-Modus:**
  * Auf der Startseite gibt es „New project“ (`p`) und „Open project“ (`l`).
  * Im New-Project-Popup wechselt `Tab` zwischen Name und Sprache. Wenn die Sprachliste aktiv ist, wird beim Tippen gesucht, `↑↓` wählt aus, `Enter` legt das Projekt an.
  * `Alt+R` baut und startet das Projekt.
* Build-/Run-Befehle laufen jetzt auch, wenn das Terminal PowerShell ist (vorher scheiterte `&&`).

## Neu in v0.3.9

* **`Entf` löscht Dateien und Ordner:**
  * GUI: für die angeklickte Datei oder die Datei unter der Maus, auch wenn der Cursor im Editor steht.
  * TUI: im Datei-Explorer für den markierten Eintrag.
  * Vorher kommt eine Abfrage (im TUI: `Enter`/`y` löscht, `Esc`/`n` bricht ab). Gelöschtes landet im Papierkorb.
  * Die Abfrage lässt sich mit der Einstellung `explorer.confirmDelete` abschalten.

## Neu in v0.3.8

* **Dateien per Maus kopieren und einfügen (GUI):**
  * Maus über eine Datei → `Ctrl+C` (oder `Ctrl+X`) nimmt diese Datei, ohne vorher zu klicken.
  * Maus über einen Ordner → `Ctrl+V` fügt dort ein. Über einer Datei landet es in deren Ordner, über leerer Fläche im Projektordner.
  * Ohne Maus über dem Explorer gilt wie bisher die angeklickte Datei.
  * Das klappt auch, während der Cursor im Editor steht. Der Editor kopiert dann keinen Text mit.
  * Eine kurze Meldung unten rechts bestätigt das Kopieren.

## Neu in v0.3.7

* **Duplizieren:** legt eine Kopie direkt neben der Datei an.
  * GUI: `Ctrl+D` im Explorer oder Rechtsklick → „Duplicate".
  * TUI: `c` im Datei-Explorer.
  * Ordner gehen auch.
* **Namen von Kopien** (beim Duplizieren und beim Einfügen mit `Ctrl+V`):
  * Normale Dateien: `notes.txt` → `notes-copy.txt` → `notes-copy-2.txt`.
  * Java-Dateien: `Main.java` → `MainCopy.java` → `MainCopy2.java`. Der Klassenname in der Datei wird mit umbenannt, damit sie gleich kompiliert. Ein Bindestrich wäre in Java ungültig.

## Neu in v0.3.6

* **TUI: Neue Datei / neuer Ordner per Popup.** `n` (Datei) bzw. `N` (Ordner) im Datei-Explorer öffnet ein kleines Fenster für den Namen.
  * Probleme wie „existiert schon" oder ungültige Zeichen zeigt es sofort rot an.
  * Unterordner gehen direkt mit (`util/Helper.java`).
  * Eine neue `.java`-Datei bekommt ein Klassengerüst und wird gleich geöffnet.
* **TUI: `F2` benennt um** (alternativ `r`), wie in VS Code. Der Name ohne Endung ist vorausgewählt. Offene Tabs folgen der Umbenennung.
* **Dateien kopieren, ausschneiden und einfügen (GUI und TUI):**
  * Kürzel `Ctrl+C`, `Ctrl+X`, `Ctrl+V`; im GUI auch über das Rechtsklick-Menü.
  * Beim Kopieren an eine Stelle, wo es den Namen schon gibt, entsteht eine Kopie mit neuem Namen (seit v0.3.7: `notes-copy.txt` bzw. `MainCopy.java`).
  * Ausgeschnittene Einträge werden im GUI abgeblendet. Nach dem Einfügen ist die Zwischenablage leer.
  * Offene Tabs folgen verschobenen Dateien.
  * Im TUI wird in den angezeigten Ordner eingefügt.
* Kontextmenü im GUI-Explorer: Tastenkürzel stehen jetzt sauber rechtsbündig.

## Neu in v0.3.5

* **`Ctrl+←/→` wie in VS Code** (GUI und TUI):
  * Leerzeichen werden übersprungen, dann geht es bis zum Ende bzw. Anfang des nächsten Worts. Eine Folge von Satzzeichen wie `");` zählt als ein Wort.
  * Ein einzelner Punkt vor einem Wort wird mitgenommen (`.out`).
  * Am Zeilenende geht es in die nächste Zeile, nicht mehr bis ans Dateiende.
  * Mit `Shift` wird markiert.

## Neu in v0.3.4

* **GUI-Editor: `Ctrl+↑/↓`** springt wie im TUI zu Anfang und Ende von Methoden und Klassen (statt an Dateianfang/-ende). Mit `Shift` wird markiert. `Ctrl+←/→` und `Ctrl+Shift+←/→` springen bzw. markieren wortweise.
* **TUI: `Ctrl+E`** öffnet den Datei-Explorer im Ordner der aktuellen Datei. Die Datei bleibt dabei offen (anders als `Ctrl+W` oder `:q`). Mit `Esc` oder `Ctrl+A/D` geht es zurück in den Editor.

## Neu in v0.3.3

* **TUI: `Ctrl+↑/↓`** springt zum nächsten/vorherigen „Point of Interest“: Anfang oder Ende einer Methode, eines Konstruktors oder einer Klasse. In anderen Sprachen sind das Anfang und Ende der äußeren `{ }`-Blöcke. Gibt es keinen weiteren POI, bleibt der Cursor stehen. Mit `Shift` wird markiert.
* **TUI-Datei-Explorer mit Outline**: Für die ausgewählte Java-Datei steht unter der Dateiliste eine Outline mit Klassen, Feldern und Methoden. Mit `Tab` wechselst du hinein, mit `W/S` wählst du aus, `Enter` öffnet die Datei direkt an dieser Stelle. `Tab` oder `Esc` führen zurück zur Liste. Ein Mausklick geht auch.

## Neu in v0.3.2

* **TUI: `Ctrl+W`** schließt den aktuellen Tab. Beim letzten Tab öffnet sich der Datei-Manager. Bei ungespeicherten Änderungen kommt ein Hinweis (`:wq` oder `:q!`).
* **TUI: `Ctrl+↑/↓`** springt zum vorherigen/nächsten Absatz (Leerzeile), mit `Shift` wird markiert (ab v0.3.3: zu Methoden-/Klassen-Grenzen).
* `Ctrl+Backspace` löscht im Insert-Modus weiterhin ein Wort.

## Neu in v0.3.1

* **TUI: Ctrl/Shift + Pfeiltasten** wie in VS Code:
  * `Ctrl+←/→` springt wortweise.
  * `Shift+Pfeile` und `Ctrl+Shift+←/→` markieren. Im Normal-Modus startet das eine Visual-Auswahl, im Insert-Modus ersetzt Tippen die Auswahl.
  * `Ctrl+↑/↓` scrollt, `Ctrl+Home/End` springen an Dateianfang/-ende, `Ctrl+Backspace` löscht ein Wort.
* **TUI: `Ctrl+A` / `Ctrl+D`** wechseln zum linken / rechten Tab.
* **TUI: Datei-Manager erst nach `:q` / `:wq`** (als ganzes Fenster).
  * `Esc` im Normal-Modus öffnet ihn nicht mehr.
  * Der Datei-Baum neben dem Editor ist standardmäßig aus (`Space e` oder `Alt+B` zeigt ihn).
* **GUI**:
  * Knopf für den Terminal-/nvim-Modus in der Titelleiste (neben dem Fokus-Auge).
  * Abstand zwischen Titelleiste und Explorer/Editor.
  * Die helle Linie oben am Shell-Panel ist weg.

## Neu in v0.3.0

* **Terminal-Modus (TUI)**: Die ganze IDE wird zu einem Zeichenraster wie nvim oder htop.
  * Überall gleich große Schrift, Icons als Nerd-Font-Glyphen, keine Bilder.
  * Rahmenlinien werden zellgenau gezeichnet, damit sie lückenlos verbinden.
  * Einschalten: Willkommensseite → „Terminal Mode (TUI)“, View-Menü, `Alt+Shift+M` oder Setting `workbench.mode`.
  * Zurück in die GUI: `:gui`, `Alt+Shift+M` oder der kleine **GUI**-Knopf oben rechts. Er erscheint nur, wenn man die Maus bewegt.
  * **Menüs** (Start, Dateien): `W/S` oder Pfeiltasten wählen, `A/D` bzw. ←/→ für zurück/hinein, `Space`/`E`/`Enter` öffnen, `Esc` zurück.
  * Im Datei-Menü gibt es außerdem: `/` filtern, `n` neue Datei, `N` neuer Ordner, `o` als Projekt öffnen, Vorschau rechts.
  * **Editor wie nvim**: Normal/Insert/Visual/V-Line.
    * Bewegen: `hjkl w b e 0 ^ $ gg G { } %`, `f/t`.
    * Bearbeiten: `d c y` mit Bewegungen oder Textobjekten (`diw`, `ci(`, `ya"` …), `dd yy p P x J ~ r u Ctrl+R`.
    * Suche: `/ n N *`.
  * **Befehle**: `:w :q :wq :x :wa :qa :e datei :42 :%s/a/b/g :set rnu :colo Name :term :run :tree :help`.
  * **Esc**: im Insert-Modus zurück zu Normal, im Normal-Modus noch einmal Esc → Datei-Menü. `:wq` speichert, schließt und öffnet den Datei-Explorer im Ordner der Datei.
  * **Weitere Tasten**:
    * Leertaste-Leader: `Space e` Baum, `f` Dateien, `t` Terminal, `r` Run.
    * Global: `Alt+R` Run, `Alt+X` Stop, `Alt+T` Terminal, `Alt+B` Baum, `Alt+H` Hilfe, `Alt+C` Theme.
  * **Autovervollständigung** im Insert-Modus (automatisch, oder mit `Ctrl+Space`).
  * **Maus optional** (`tui.mouse`): klicken setzt den Cursor, ziehen markiert, Doppelklick markiert ein Wort, Mausrad scrollt. `Ctrl+C/V/X` funktionieren.
  * **Eigene Themes**: Midnight (Standard), Ember, Moss, Amber, Paper (hell) und „IDE theme“ (übernimmt das GUI-Theme).
  * Weitere Settings: `tui.fontSize`, `tui.fontFamily` (leer = ein installierter Nerd Font, sonst die Editor-Schrift), `tui.tree`.
* **Schrift-Fixes**:
  * Schriftgrößen sind jetzt echte Pixel wie in VS Code. Die UI-Schrift ist nicht mehr zu klein.
  * Code steht im Editor vertikal mittig in der Zeile, statt über ihr zu „schweben“.
  * Schriftwechsel bei offenem Editor erzeugt keinen Zeichensalat mehr.
* **Layout wie VS Code**:
  * Seitenleiste und Editor sind abgerundete Karten mit kleinem Abstand (`workbench.layout.style/gap/radius`, „flat“ für das alte Aussehen).
  * Abschnittstitel in normaler Schreibweise.
  * Leerer Editor mit Logo-Wasserzeichen und Aktionen mit Tasten-Kästchen.

## Neu in v0.2.0

* **Fokus-Modus**: Zeilennummern bleiben am Fensterrand, der Editor nutzt die ganze Breite. „Center the code“ (Designer → Focus mode) ist optional und standardmäßig aus. Button „Exit focus“ oben rechts.
* **Schriften**: Interface-Schrift wird nach ihren echten Maßen skaliert und zentriert (nicht mehr zu klein / zu tief).
* **Schriftauswahl** im Designer: Liste aller installierten Schriften, jede in ihrer eigenen Schrift dargestellt, mit Suche und „nur Monospace“.
* **Aufgeräumteres UI**: ein Menü-Button statt File/Edit/Selection…, Suchleiste in der Titelleiste, ruhigere Tabs und Aktivitätsleiste.
* **Neue Alt-Shortcuts**, **Controls-Bildschirm** zum Umbelegen, Cheatsheet sortiert nach Nutzung (`data/usage.json`).
* **Neovim-Statusleiste**: Hover ist jetzt ein abgerundetes, eingerücktes Feld, das sich der Segmentfarbe anpasst; Höhe und Schrift folgen der UI-Schriftgröße.

## Neu in v0.1.0

* **Designer-Tab** (Pinsel-Symbol links): Theme-Karten, Icon-Stil, Schriften, UI-Text-Versatz, Statusleiste, Animationen, Shell-Transparenz, Fokus-Modus.
* **Shell** statt Problems/Output/Terminal: eine schwebende, halbtransparente Shell über dem Editor. F5 startet das Programm direkt in dieser Shell (`terminal.integrated.runInShell`).
* **Statusleiste** im Neovim-Stil (Modus-Block, Powerline-Pfeile) oder minimal.
* **Fokus-Modus**, sanfte Animationen (einstellbar: smooth / subtle / off), weicher Cursor.
* **Cheatsheet** (`?` oben rechts), auch als eigenes Fenster, das man oben anpinnen kann.

Ältere Versionen liegen unter `versions/`.

## Java-Projekte

* Quellordner: `src/main/java` oder `src` (einstellbar: `java.sourcePaths`)
* Bibliotheken: `lib/*.jar` (`java.classpath`)
* Ausgabe: `out/` (`java.outputPath`)
* Einzelne `.java`-Dateien ohne Projekt werden direkt im Source-Launch-Modus gestartet.

## Eigene Themes

*Preferences → Create Theme From Current* kopiert das aktive Theme nach `themes/`.
Datei bearbeiten, speichern, und die Änderung ist sofort sichtbar. VS Code-Themes (`colors` + `tokenColors`) kann man einfach in `themes/` legen.
Einzelne Farben lassen sich auch per `workbench.colorCustomizations` / `editor.tokenColorCustomizations` in den Settings überschreiben.

## Selbst bauen

```powershell
.\build.ps1
```

Voraussetzungen: rustup (`stable-x86_64-pc-windows-gnu`) und MinGW (`scoop install mingw`).
