//! Sistemski clipboard (Ctrl+Shift+C/V) i "primary" selekcija
//! (označi = kopirano, srednji klik = paste) — radi na Waylandu i X11.

use arboard::{GetExtLinux, LinuxClipboardKind, SetExtLinux};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Clipboard,
    Primary,
}

impl From<Kind> for LinuxClipboardKind {
    fn from(k: Kind) -> Self {
        match k {
            Kind::Clipboard => LinuxClipboardKind::Clipboard,
            Kind::Primary => LinuxClipboardKind::Primary,
        }
    }
}

pub struct Clipboard {
    inner: Option<arboard::Clipboard>,
}

impl Clipboard {
    pub fn new() -> Self {
        let inner = arboard::Clipboard::new()
            .map_err(|e| eprintln!("rterm: clipboard nije dostupan: {e}"))
            .ok();
        Self { inner }
    }

    pub fn set(&mut self, kind: Kind, text: String) {
        if text.is_empty() {
            return;
        }
        if let Some(cb) = self.inner.as_mut()
            && let Err(e) = cb.set().clipboard(kind.into()).text(text)
        {
            eprintln!("rterm: kopiranje nije uspelo: {e}");
        }
    }

    pub fn get(&mut self, kind: Kind) -> Option<String> {
        self.inner.as_mut()?.get().clipboard(kind.into()).text().ok()
    }
}
