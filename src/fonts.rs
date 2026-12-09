//! Fontovi preko fontconfig-a (fc-list / fc-match).

use std::process::Command;

fn run(args: &[&str]) -> String {
    Command::new(args[0])
        .args(&args[1..])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Sve instalirane monospace porodice fontova, sortirane.
pub fn list_mono() -> Vec<String> {
    let mut list: Vec<String> = run(&["fc-list", ":spacing=mono", "family"])
        .lines()
        // "DejaVu Sans Mono,DejaVu Sans Mono Book" -> prvo ime
        .filter_map(|l| l.split(',').next())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    list.sort_by_key(|s| s.to_lowercase());
    list.dedup();
    list
}

fn installed(family: &str) -> bool {
    !run(&["fc-list", family, "family"]).is_empty()
}

/// Vraća font koji će se stvarno koristiti:
/// traženi ako je instaliran, inače JetBrains Mono, inače sistemski monospace.
pub fn resolve(requested: &str) -> String {
    let requested = requested.trim();
    if !requested.is_empty() {
        if installed(requested) {
            return requested.to_string();
        }
        eprintln!("rterm: font „{requested}“ nije instaliran, koristim automatski izbor");
    }
    const PREFERRED: &str = "JetBrains Mono";
    if installed(PREFERRED) {
        return PREFERRED.into();
    }
    let sys = run(&["fc-match", "-f", "%{family[0]}", "monospace"]);
    if sys.is_empty() { "monospace".into() } else { sys }
}
