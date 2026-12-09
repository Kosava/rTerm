//! Podešavanja: ~/.config/rterm/rterm.toml
//!
//! Svako polje ima podrazumevanu vrednost, pa fajl može da sadrži samo ono
//! što menjaš. Izmene fajla se primenjuju odmah, bez restarta.

use std::path::PathBuf;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Ime teme (ugrađene ili iz ~/.config/rterm/themes/)
    pub theme: String,
    pub font: FontConfig,
    pub cursor: CursorConfig,
    pub terminal: TerminalConfig,
    pub window: WindowConfig,
    pub dropdown: DropdownConfig,
    pub mouse: MouseConfig,
}

/// Šta radi desni klik u terminalu
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RightClick {
    /// Kao Windows Terminal: ako je nešto označeno — kopiraj, inače nalepi
    CopyPaste,
    /// Uvek nalepi iz clipboard-a
    Paste,
    /// Ništa (desni klik ide samo programima koji traže miš)
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseConfig {
    pub right_click: RightClick,
}

impl Default for MouseConfig {
    fn default() -> Self {
        Self { right_click: RightClick::CopyPaste }
    }
}

/// `rterm --dropdown`: veličina u procentima ekrana
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DropdownConfig {
    pub width: u32,
    pub height: u32,
}

impl Default for DropdownConfig {
    fn default() -> Self {
        Self { width: 100, height: 45 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FontConfig {
    /// Prazno = JetBrains Mono ako postoji, inače sistemski monospace
    pub family: String,
    pub size: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CursorShape {
    Block,
    Beam,
    Underline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CursorConfig {
    pub shape: CursorShape,
    pub blink: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalConfig {
    /// Broj linija istorije
    pub scrollback: usize,
    /// Prazno = $SHELL
    pub shell: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TabBarMode {
    /// Uvek prikazana
    Always,
    /// Sakrivena kad je otvoren samo jedan tab
    Auto,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub tab_bar: TabBarMode,
    /// Pitaj pre zatvaranja taba/prozora u kome radi program
    pub confirm_close: bool,
    /// Razmak oko teksta u pikselima
    pub padding: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "Catppuccin Mocha".into(),
            font: FontConfig::default(),
            cursor: CursorConfig::default(),
            terminal: TerminalConfig::default(),
            window: WindowConfig::default(),
            dropdown: DropdownConfig::default(),
            mouse: MouseConfig::default(),
        }
    }
}

impl Default for FontConfig {
    fn default() -> Self {
        Self { family: String::new(), size: 14.0 }
    }
}

impl Default for CursorConfig {
    fn default() -> Self {
        Self { shape: CursorShape::Block, blink: true }
    }
}

impl Default for TerminalConfig {
    fn default() -> Self {
        Self { scrollback: 10_000, shell: String::new() }
    }
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self { tab_bar: TabBarMode::Always, confirm_close: true, padding: 6.0 }
    }
}

const HEADER: &str = "\
# rTerm podešavanja
# Izmene se primenjuju odmah, bez restarta.
# Isto se menja i iz prozora Podešavanja (Ctrl+Shift+P ili ⚙ u traci).
#
# theme            ime ugrađene teme ili fajla iz ~/.config/rterm/themes/
# font.family      prazno = JetBrains Mono ako postoji, inače sistemski monospace
# cursor.shape     \"block\", \"beam\" ili \"underline\"
# terminal.shell   prazno = $SHELL
# window.tab_bar   \"always\" ili \"auto\" (sakrij kad je samo jedan tab)
# dropdown         širina i visina u % ekrana za `rterm --dropdown`
# mouse.right_click  \"copy-paste\" (kao Windows Terminal), \"paste\" ili \"none\"

";

pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("rterm")
}

pub fn config_path() -> PathBuf {
    config_dir().join("rterm.toml")
}

pub fn modified(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl Config {
    /// Učitava config; ako ne postoji, pravi ga sa podrazumevanim vrednostima.
    /// Greška u fajlu ne ruši program — javlja se i koriste se podrazumevane vrednosti.
    pub fn load() -> Result<Self, String> {
        let path = config_path();
        match std::fs::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let cfg = Self::default();
                let _ = cfg.save();
                Ok(cfg)
            }
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = config_path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let body = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        // Upis u privremeni fajl pa rename — config nikad ne ostane polovičan
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, format!("{HEADER}{body}"))?;
        std::fs::rename(tmp, path)
    }
}
