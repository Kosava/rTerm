//! Prevod Slint tastera u bajtove koje terminal očekuje.

use alacritty_terminal::term::TermMode;
use slint::platform::Key;

fn is(text: &str, key: Key) -> bool {
    let s: slint::SharedString = key.into();
    s.as_str() == text
}

/// Vraća bajtove za slanje u PTY, ili `None` ako taster ne znači ništa terminalu.
pub fn key_to_bytes(text: &str, ctrl: bool, alt: bool, mode: TermMode) -> Option<Vec<u8>> {
    // Strelice: u "application cursor" režimu (vim, less...) šalju ESC O x
    let app = mode.contains(TermMode::APP_CURSOR);
    let arrow = |c: char| -> Vec<u8> {
        if app { format!("\x1bO{c}") } else { format!("\x1b[{c}") }.into_bytes()
    };

    let special: Option<Vec<u8>> = if is(text, Key::UpArrow) {
        Some(arrow('A'))
    } else if is(text, Key::DownArrow) {
        Some(arrow('B'))
    } else if is(text, Key::RightArrow) {
        Some(arrow('C'))
    } else if is(text, Key::LeftArrow) {
        Some(arrow('D'))
    } else if is(text, Key::Home) {
        Some(arrow('H'))
    } else if is(text, Key::End) {
        Some(arrow('F'))
    } else if is(text, Key::PageUp) {
        Some(b"\x1b[5~".to_vec())
    } else if is(text, Key::PageDown) {
        Some(b"\x1b[6~".to_vec())
    } else if is(text, Key::Insert) {
        Some(b"\x1b[2~".to_vec())
    } else if is(text, Key::Delete) {
        Some(b"\x1b[3~".to_vec())
    } else if is(text, Key::Backspace) {
        Some(if ctrl { vec![0x08] } else { vec![0x7f] })
    } else if is(text, Key::Return) {
        Some(vec![b'\r'])
    } else if is(text, Key::Tab) {
        Some(vec![b'\t'])
    } else if is(text, Key::Backtab) {
        Some(b"\x1b[Z".to_vec())
    } else if is(text, Key::Escape) {
        Some(vec![0x1b])
    } else {
        function_key(text)
    };

    if let Some(mut bytes) = special {
        if alt {
            bytes.insert(0, 0x1b);
        }
        return Some(bytes);
    }

    // Modifikatori sami za sebe (Shift, Ctrl...) i ostali privatni Slint kodovi
    // (Slint ih šalje kao '\u{10}'..'\u{18}' i znakove iz privatnog Unicode opsega.)
    let ch = text.chars().next()?;
    if text.chars().count() == 1
        && (('\u{10}'..='\u{18}').contains(&ch) || ('\u{F700}'..='\u{F8FF}').contains(&ch))
    {
        return None;
    }

    // Ctrl+slovo -> kontrolni znak (Ctrl+C = 0x03 ...)
    if ctrl && text.chars().count() == 1 {
        let c = ch.to_ascii_lowercase();
        let byte = match c {
            'a'..='z' => Some(c as u8 - b'a' + 1),
            '@' | ' ' | '2' => Some(0),
            '[' | '3' => Some(0x1b),
            '\\' | '4' => Some(0x1c),
            ']' | '5' => Some(0x1d),
            '^' | '6' => Some(0x1e),
            '_' | '-' | '7' => Some(0x1f),
            _ => None,
        };
        if let Some(b) = byte {
            return Some(if alt { vec![0x1b, b] } else { vec![b] });
        }
    }

    let mut bytes = text.as_bytes().to_vec();
    if alt {
        bytes.insert(0, 0x1b);
    }
    Some(bytes)
}

fn function_key(text: &str) -> Option<Vec<u8>> {
    let keys = [
        (Key::F1, "\x1bOP"),
        (Key::F2, "\x1bOQ"),
        (Key::F3, "\x1bOR"),
        (Key::F4, "\x1bOS"),
        (Key::F5, "\x1b[15~"),
        (Key::F6, "\x1b[17~"),
        (Key::F7, "\x1b[18~"),
        (Key::F8, "\x1b[19~"),
        (Key::F9, "\x1b[20~"),
        (Key::F10, "\x1b[21~"),
        (Key::F11, "\x1b[23~"),
        (Key::F12, "\x1b[24~"),
    ];
    keys.into_iter().find(|(k, _)| is(text, k.clone())).map(|(_, s)| s.as_bytes().to_vec())
}
