//! Šeme boja: ugrađene + korisničke iz ~/.config/rterm/themes/*.toml
//!
//! Korisnička tema sa istim imenom kao ugrađena je zamenjuje.

use serde::Deserialize;

use crate::config::config_dir;

#[derive(Debug, Clone, Deserialize)]
pub struct Scheme {
    pub name: String,
    pub foreground: String,
    pub background: String,
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    pub selection: Option<String>,
    /// 8 osnovnih boja: crna, crvena, zelena, žuta, plava, magenta, cijan, bela
    pub normal: [String; 8],
    /// 8 svetlih varijanti istim redom
    pub bright: [String; 8],
}

/// Ugrađene teme, u istom formatu kao korisnički fajlovi.
const BUILTIN: &[&str] = &[
    r##"
name = "Catppuccin Mocha"
foreground = "#cdd6f4"
background = "#1e1e2e"
cursor = "#f5e0dc"
selection = "#585b70"
normal = ["#45475a", "#f38ba8", "#a6e3a1", "#f9e2af", "#89b4fa", "#f5c2e7", "#94e2d5", "#bac2de"]
bright = ["#585b70", "#f38ba8", "#a6e3a1", "#f9e2af", "#89b4fa", "#f5c2e7", "#94e2d5", "#a6adc8"]
"##,
    r##"
name = "Catppuccin Latte"
foreground = "#4c4f69"
background = "#eff1f5"
cursor = "#dc8a78"
selection = "#acb0be"
normal = ["#5c5f77", "#d20f39", "#40a02b", "#df8e1d", "#1e66f5", "#ea76cb", "#179299", "#acb0be"]
bright = ["#6c6f85", "#d20f39", "#40a02b", "#df8e1d", "#1e66f5", "#ea76cb", "#179299", "#bcc0cc"]
"##,
    r##"
name = "Dracula"
foreground = "#f8f8f2"
background = "#282a36"
cursor = "#f8f8f2"
selection = "#44475a"
normal = ["#21222c", "#ff5555", "#50fa7b", "#f1fa8c", "#bd93f9", "#ff79c6", "#8be9fd", "#f8f8f2"]
bright = ["#6272a4", "#ff6e6e", "#69ff94", "#ffffa5", "#d6acff", "#ff92df", "#a4ffff", "#ffffff"]
"##,
    r##"
name = "Gruvbox Dark"
foreground = "#ebdbb2"
background = "#282828"
cursor = "#ebdbb2"
selection = "#504945"
normal = ["#282828", "#cc241d", "#98971a", "#d79921", "#458588", "#b16286", "#689d6a", "#a89984"]
bright = ["#928374", "#fb4934", "#b8bb26", "#fabd2f", "#83a598", "#d3869b", "#8ec07c", "#ebdbb2"]
"##,
    r##"
name = "Nord"
foreground = "#d8dee9"
background = "#2e3440"
cursor = "#d8dee9"
selection = "#434c5e"
normal = ["#3b4252", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#88c0d0", "#e5e9f0"]
bright = ["#4c566a", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#8fbcbb", "#eceff4"]
"##,
    r##"
name = "Tokyo Night"
foreground = "#c0caf5"
background = "#1a1b26"
cursor = "#c0caf5"
selection = "#33467c"
normal = ["#15161e", "#f7768e", "#9ece6a", "#e0af68", "#7aa2f7", "#bb9af7", "#7dcfff", "#a9b1d6"]
bright = ["#414868", "#f7768e", "#9ece6a", "#e0af68", "#7aa2f7", "#bb9af7", "#7dcfff", "#c0caf5"]
"##,
    r##"
name = "Solarized Dark"
foreground = "#839496"
background = "#002b36"
cursor = "#93a1a1"
selection = "#073642"
normal = ["#073642", "#dc322f", "#859900", "#b58900", "#268bd2", "#d33682", "#2aa198", "#eee8d5"]
bright = ["#002b36", "#cb4b16", "#586e75", "#657b83", "#839496", "#6c71c4", "#93a1a1", "#fdf6e3"]
"##,
    r##"
name = "One Dark"
foreground = "#abb2bf"
background = "#282c34"
cursor = "#528bff"
selection = "#3e4451"
normal = ["#282c34", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#abb2bf"]
bright = ["#5c6370", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#ffffff"]
"##,
];

const EXAMPLE: &str = r##"# Primer korisničke teme za rTerm.
# Kopiraj ovaj fajl u npr. moja-tema.toml (bez .example), izmeni boje,
# pa izaberi temu u Podešavanjima ili upiši `theme = "Moja tema"` u rterm.toml.
# Izmene u fajlu teme se primenjuju odmah.

name = "Moja tema"
foreground = "#d0d0d0"
background = "#151515"
cursor = "#ffcc00"      # opciono
selection = "#404040"   # opciono
#          crna       crvena     zelena     žuta       plava      magenta    cijan      bela
normal = ["#202020", "#e05561", "#8cc265", "#d18f52", "#4aa5f0", "#c162de", "#42b3c2", "#d0d0d0"]
bright = ["#505050", "#ff616e", "#a5e075", "#f0a45d", "#4dc4ff", "#de73ff", "#4cd1e0", "#ffffff"]
"##;

pub fn themes_dir() -> std::path::PathBuf {
    config_dir().join("themes")
}

/// Sve dostupne teme: ugrađene, pa korisničke (korisnička zamenjuje istoimenu).
/// Greške u korisničkim fajlovima se ispisuju, a fajl se preskače.
pub fn load_all() -> Vec<Scheme> {
    let mut list: Vec<Scheme> = BUILTIN
        .iter()
        .map(|t| toml::from_str(t).expect("ugrađena tema je ispravna"))
        .collect();

    let dir = themes_dir();
    if !dir.exists() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("moja-tema.toml.example"), EXAMPLE);
    }

    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .collect();
    files.sort();

    for path in files {
        let parsed = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| toml::from_str::<Scheme>(&t).map_err(|e| e.to_string()));
        match parsed {
            Ok(scheme) => {
                list.retain(|s| s.name != scheme.name);
                list.push(scheme);
            }
            Err(e) => eprintln!("rterm: tema {} nije učitana: {e}", path.display()),
        }
    }
    list
}

/// Najnovije vreme izmene među fajlovima tema (za živo učitavanje)
pub fn dir_stamp() -> Option<std::time::SystemTime> {
    let dir = themes_dir();
    let mut newest = crate::config::modified(&dir);
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let m = crate::config::modified(&entry.path());
        if m > newest {
            newest = m;
        }
    }
    newest
}
