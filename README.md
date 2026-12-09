# rTerm

**A fast, lightweight terminal for Linux (Wayland and X11), written in Rust with a Slint interface.** Tabs,
split panes, search through the scrollback, clickable links, a Yakuake/Guake-style dropdown mode and themes
that change live. Terminal emulation is done by `alacritty_terminal`, the same core Alacritty uses.

[Srpski](README.sr.md) · License: [GPL-3.0](LICENSE)

## Features

- **Tabs:** a new tab opens in the same folder, titles follow the running program, background tabs show
  activity, and tabs can be renamed, reordered and asked for confirmation before closing while something runs.
- **Panes:** split any tab right or down as many times as you like. Drag the dividers with the mouse, and
  temporarily zoom one pane over the whole tab.
- **Search** through the screen and the whole scrollback: every match highlighted, with a counter,
  case sensitivity and regular expressions.
- **Links:** Ctrl+click opens addresses in the text and OSC 8 hyperlinks (`ls --hyperlink=auto`, gcc, systemd).
- **Dropdown mode:** `rterm --dropdown` shows and hides a terminal at the top of the screen, and the sessions
  stay alive.
- **8 themes** plus your own. The tab bar and Settings take their colors from the theme.
- **Live settings:** the Settings window (Ctrl+Shift+P) or `rterm.toml`. Every change, including edits to the
  file, shows immediately, without a restart.
- **Colors and text:** 16, 256 and truecolor; bold, italic and underline; block, beam or underline cursor,
  blinking or not.
- **Mouse and clipboard:** word and line selection, the primary selection and middle-click paste, a Windows
  Terminal-style right click (copy or paste), and mouse reporting to programs (htop, mc, vim…).

## Installation

### Arch Linux (AUR)

```sh
yay -S rterm        # latest release
yay -S rterm-git    # latest main
```

(`paru` works the same way.) The PKGBUILDs are in [`packaging/aur/`](packaging/aur/).

### Arch Linux (from this repository)

```sh
git clone https://github.com/Kosava/rTerm.git
cd rTerm/packaging/arch
makepkg -si
```

The package installs `/usr/bin/rterm`, a `.desktop` file and an icon, so rTerm shows up in the application menu.

Building needs `rust` (or `rustup`) and `fontconfig`. The recommended font is `ttf-jetbrains-mono`; without it
rTerm uses the system `monospace` font.

### From source

```sh
cargo build --release
./target/release/rterm
```

For development `cargo run --release` from the project root is enough. On other distributions, besides Rust you
need the development packages for fontconfig, freetype, OpenGL (libglvnd), Wayland, xkbcommon and X11 (libx11,
libxcursor, libxrandr, libxi).

## Command line

| Command | Does |
|---|---|
| `rterm` | a normal window |
| `rterm --dropdown` | the dropdown terminal; calling it again hides or shows it |
| `rterm --version` | version |
| `rterm --help` | help |

## Settings

Open them with **Ctrl+Shift+P** or the ⚙ button in the tab bar. Every change shows in the terminal right away.
"Save" writes it to the config file, and "Cancel" (or Esc) puts things back as they were.

You can also edit **`~/.config/rterm/rterm.toml`** directly; it is created on first start. Changes to the file
apply by themselves, without a restart. If the file has an error, rTerm shows it at the bottom of the window and
keeps the previous settings. `$XDG_CONFIG_HOME` is respected.

```toml
theme = "Catppuccin Mocha"

[font]
family = ""        # empty = JetBrains Mono if installed, otherwise the system monospace font
size = 14.0

[cursor]
shape = "block"    # "block", "beam" or "underline"
blink = true

[terminal]
scrollback = 10000
shell = ""         # empty = $SHELL; can also be "fish" or "bash --login"

[mouse]
right_click = "copy-paste"  # like Windows Terminal; or "paste" (always paste), "none"

[window]
tab_bar = "always" # or "auto" = hide when there is only one tab
confirm_close = true
padding = 6.0

[dropdown]
width = 100        # % of the screen width
height = 45        # % of the screen height
```

### Themes

Built in: Catppuccin Mocha, Catppuccin Latte, Dracula, Gruvbox Dark, Nord, Tokyo Night, Solarized Dark and
One Dark.

To make your own, create `~/.config/rterm/themes/<name>.toml`. There is an example, `moja-tema.toml.example`,
in the same folder. A theme with the same name as a built-in one replaces it, and theme changes also apply
immediately.

## Dropdown (like Yakuake / Guake)

```sh
rterm --dropdown
```

The first call starts a borderless terminal at the top of the screen. Every following call hides or shows it,
and the sessions, tabs and panes stay alive while it is hidden. That is why you bind this command to a key. The
size (in % of the screen) is set in Settings or in `[dropdown]` in `rterm.toml`.

### labwc

In `~/.config/labwc/rc.xml` (then `labwc --reconfigure`):

```xml
<keyboard>
  <keybind key="F12">
    <action name="Execute" command="rterm --dropdown" />
  </keybind>
</keyboard>

<windowRules>
  <!-- The dropdown has app_id "rterm-dropdown" -->
  <windowRule identifier="rterm-dropdown" serverDecoration="no"
              skipTaskbar="yes" skipWindowSwitcher="yes">
    <action name="MoveTo" x="0" y="0" />
  </windowRule>
</windowRules>
```

On Wayland a program may not choose where its window goes; the compositor does that, so the rule needs
`MoveTo`. If the width is not 100 %, set `x` so the window is centered (e.g. for 80 % on a 1920 px screen:
`x="192"`). On X11 rTerm positions itself. A normal rTerm window has app_id `rterm`.

## Links

Hold **Ctrl** and move the mouse over a link: it gets underlined and the cursor becomes a hand. **Ctrl+click**
opens it in the default program (`xdg-open`).

- Addresses in the text are recognized: `https://`, `http://`, `ftp://`, `file://`, `mailto:`, `ssh://`,
  `git://`, `gemini://`. Trailing punctuation ("…/page).") is cut off.
- OSC 8 hyperlinks that programs mark themselves work too (e.g. `ls --hyperlink=auto`, gcc, systemd).
- For safety, only the schemes listed above are opened.

## Search

Ctrl+Shift+F opens a bar in the corner of the active pane. It searches the whole screen and the scrollback;
every visible match is highlighted, the current one more strongly. The counter shows "current/total".

- **Aa:** match case. When it is off, a "smart" rule applies: a query with a capital letter is still matched
  exactly.
- **.\*:** the query is a regular expression (e.g. `err(or)?\b`), otherwise plain text.

## Keyboard and mouse

| Action | How |
|---|---|
| Copy / paste | Ctrl+Shift+C / Ctrl+Shift+V |
| Primary selection | select with the mouse, paste with a middle click |
| Right click (like Windows Terminal) | copies if something is selected; otherwise pastes |
| Select word / line | double / triple click |
| Scroll the history | wheel (Shift = faster), Shift+PgUp/PgDn, Shift+Home/End, or the scrollbar on the right: drag it, or click the track to jump there |
| Select in htop/mc/vim | hold Shift while selecting |
| New tab (in the same folder) | Ctrl+Shift+T, the + button, double-click an empty part of the tab bar |
| Close pane (the last pane closes the tab) | Ctrl+Shift+W |
| Close the whole tab | × or middle-click the tab |
| Split: new pane right / down | Ctrl+Shift+E / Ctrl+Shift+O |
| Focus the neighboring pane | Alt+arrow (or click) |
| Resize a pane | Alt+Shift+arrow or drag the divider |
| Zoom a pane over the whole tab and back | Ctrl+Shift+Z |
| Search | Ctrl+Shift+F; Enter = older, Shift+Enter = newer, Esc = close |
| Open a link | Ctrl+click (holding Ctrl underlines the link) |
| Show / hide the dropdown | `rterm --dropdown` (bind it to a key) |
| Next / previous tab | Ctrl+Tab / Ctrl+Shift+Tab, Ctrl+PgDn / Ctrl+PgUp |
| Jump to a tab | Alt+1 … Alt+8, Alt+9 = last |
| Move tab left / right | Ctrl+Shift+PgUp / Ctrl+Shift+PgDn |
| Rename tab | double-click the tab or Ctrl+Shift+R (empty name = automatic) |
| Settings | Ctrl+Shift+P or ⚙ |
| Bigger / smaller / normal font (temporary) | Ctrl+= / Ctrl+- / Ctrl+0 |

## Files

| File | Contents |
|---|---|
| `~/.config/rterm/rterm.toml` | settings |
| `~/.config/rterm/themes/*.toml` | your themes (example: `moja-tema.toml.example`) |
| `$XDG_RUNTIME_DIR/rterm-dropdown.sock` | connection to the running dropdown instance |

## For developers

| File | Role |
|---|---|
| `ui/main.slint` | the window, drawing text runs, cursor, keyboard input |
| `ui/tabbar.slint` | the tab bar, renaming, the close confirmation dialog, interface colors |
| `ui/settings.slint` | the Settings window |
| `ui/searchbar.slint` | the search bar |
| `src/main.rs` | startup, wiring the Slint callbacks, events from the PTY thread |
| `src/app.rs` | app state: tabs, panes, layout, keyboard, shortcuts, mouse, selection, scrolling, paste |
| `src/layout.rs` | the split tree: pane layout, neighbors, resizing |
| `src/search.rs` | search through the screen and history (text or regex) |
| `src/links.rs` | finding and opening links (URL + OSC 8) |
| `src/dropdown.rs` | dropdown mode: a single instance over a unix socket |
| `src/clipboard.rs` | clipboard and primary selection (arboard, Wayland + X11) |
| `src/mouse.rs` | mouse reporting to programs (SGR and X10 formats) |
| `src/terminal.rs` | a session: PTY + shell + `alacritty_terminal::Term` |
| `src/render.rs` | cell grid → merged "runs" for Slint |
| `src/input.rs` | keys → escape sequences (arrows, F keys, Ctrl+letter) |
| `src/config.rs` | `rterm.toml`: structure, loading, saving |
| `src/prefs.rs` | applying settings, live reload, the Settings window |
| `src/themes.rs` | built-in and user themes |
| `src/theme.rs` | a theme ready for drawing: 256 colors, interface colors |
| `src/fonts.rs` | the list of monospace fonts and font selection (fontconfig) |
| `packaging/arch/PKGBUILD` | the Arch package |
| `assets/` | icon and `.desktop` file |

### Development stages

- [x] **Stage 1:** a working shell, typing, colors (16/256/truecolor), bold/italic/underline, cursor, resize, window title
- [x] **Stage 2:** scrollback (wheel, scrollbar), selection, copy/paste, primary, mouse reporting, PKGBUILD
- [x] **Stage 3:** tabs (new in the same folder, titles, activity, renaming, reordering, close confirmation)
- [x] **Stage 4:** config file (TOML) with live reload, 8 themes + user themes, Settings window, cursor shape/blinking, zoom
- [x] **Stage 5:** split panes (split tree, dividers, pane zoom) and search (highlighted matches, regex, case)
- [x] **Stage 6:** clickable links (URL + OSC 8) and dropdown mode
- [ ] Ideas: a right-click menu, dragging tabs with the mouse, background transparency

## License

[GPL-3.0-or-later](LICENSE). rTerm uses [Slint](https://slint.dev) under its GPL-3.0 license and
[alacritty_terminal](https://github.com/alacritty/alacritty) (Apache-2.0).
