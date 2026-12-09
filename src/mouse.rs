//! Prijavljivanje miša programima koji ga traže (htop, mc, vim sa `mouse=a`...).
//!
//! Kad program uključi mouse režim, klikovi i točkić idu njemu umesto
//! našoj selekciji. Držanjem Shift-a selekcija radi i tada.

use alacritty_terminal::term::TermMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left = 0,
    Middle = 1,
    Right = 2,
    WheelUp = 64,
    WheelDown = 65,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Press,
    Release,
    /// Pomeranje (sa pritisnutim dugmetom ili bez)
    Motion,
}

#[derive(Clone, Copy, Default)]
pub struct Mods {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

/// Pravi escape sekvencu za događaj miša. `col` i `line` su 0-bazirani.
/// Vraća `None` ako program nije tražio ovu vrstu događaja.
pub fn report(
    mode: TermMode,
    button: Option<Button>,
    action: Action,
    col: usize,
    line: usize,
    mods: Mods,
) -> Option<Vec<u8>> {
    if !mode.intersects(TermMode::MOUSE_MODE) {
        return None;
    }
    if action == Action::Motion {
        let wanted = mode.contains(TermMode::MOUSE_MOTION)
            || (mode.contains(TermMode::MOUSE_DRAG) && button.is_some());
        if !wanted {
            return None;
        }
    }

    // Pomeranje bez dugmeta se kodira kao "dugme 3"
    let mut code = match button {
        Some(b) => b as u8,
        None => 3,
    };
    if action == Action::Motion {
        code += 32;
    }
    if mods.shift {
        code += 4;
    }
    if mods.alt {
        code += 8;
    }
    if mods.ctrl {
        code += 16;
    }

    let (x, y) = (col + 1, line + 1);

    if mode.contains(TermMode::SGR_MOUSE) {
        let end = if action == Action::Release { 'm' } else { 'M' };
        return Some(format!("\x1b[<{code};{x};{y}{end}").into_bytes());
    }

    // Stari X10 format: otpuštanje je uvek "dugme 3", koordinate do 223
    if action == Action::Release {
        code = 3 + (code & !3);
    }
    if x > 223 || y > 223 {
        return None;
    }
    Some(vec![0x1b, b'[', b'M', 32 + code, 32 + x as u8, 32 + y as u8])
}
