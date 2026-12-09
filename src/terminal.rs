//! Jedna terminal sesija: PTY + shell + stanje ekrana (alacritty_terminal).
//!
//! PTY čitanje i parsiranje escape sekvenci radi `EventLoop` iz
//! alacritty_terminal u svom thread-u; mi samo šaljemo unos i čitamo mrežu.

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::term::ClipboardType;

use crate::clipboard::Kind;
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{self, Term};
use alacritty_terminal::tty;

/// Događaji koje PTY thread prijavljuje UI-ju.
pub enum TermEvent {
    /// Ima novog sadržaja za crtanje
    Redraw,
    /// Shell je promenio naslov (OSC 0/2)
    Title(String),
    /// Shell se završio
    Exited,
    /// Program je poslao "zvono" (\a)
    Bell,
    /// Program traži da nešto stavimo u clipboard (OSC 52)
    ClipboardStore(Kind, String),
    /// Program traži sadržaj clipboard-a (OSC 52); funkcija ga pakuje u odgovor
    ClipboardLoad(Kind, Arc<dyn Fn(&str) -> String + Sync + Send + 'static>),
}

impl std::fmt::Debug for TermEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TermEvent::Redraw => write!(f, "Redraw"),
            TermEvent::Title(t) => write!(f, "Title({t})"),
            TermEvent::Exited => write!(f, "Exited"),
            TermEvent::Bell => write!(f, "Bell"),
            TermEvent::ClipboardStore(k, _) => write!(f, "ClipboardStore({k:?})"),
            TermEvent::ClipboardLoad(k, _) => write!(f, "ClipboardLoad({k:?})"),
        }
    }
}

fn kind(ty: ClipboardType) -> Kind {
    match ty {
        ClipboardType::Clipboard => Kind::Clipboard,
        ClipboardType::Selection => Kind::Primary,
    }
}

/// Most ka UI thread-u. Poziva se iz PTY thread-a, zato mora biti Send + Sync.
#[derive(Clone)]
pub struct Listener {
    sink: Arc<dyn Fn(TermEvent) + Send + Sync>,
    sender: Arc<std::sync::OnceLock<EventLoopSender>>,
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        match event {
            Event::Wakeup => (self.sink)(TermEvent::Redraw),
            Event::Title(t) => (self.sink)(TermEvent::Title(t)),
            Event::ResetTitle => (self.sink)(TermEvent::Title("rTerm".into())),
            Event::Exit | Event::ChildExit(_) => (self.sink)(TermEvent::Exited),
            Event::Bell => (self.sink)(TermEvent::Bell),
            Event::ClipboardStore(ty, text) => (self.sink)(TermEvent::ClipboardStore(kind(ty), text)),
            Event::ClipboardLoad(ty, fmt) => (self.sink)(TermEvent::ClipboardLoad(kind(ty), fmt)),
            // Neki programi traže odgovor (npr. upit za veličinu) — vraćamo ga u PTY.
            Event::PtyWrite(text) => {
                if let Some(s) = self.sender.get() {
                    let _ = s.send(Msg::Input(Cow::Owned(text.into_bytes())));
                }
            }
            _ => {}
        }
    }
}

/// Dimenzije mreže u ćelijama.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridSize {
    pub cols: usize,
    pub lines: usize,
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.lines
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

pub struct Session {
    pub term: Arc<FairMutex<Term<Listener>>>,
    sender: EventLoopSender,
    size: GridSize,
    cell: (u16, u16),
    /// PID shell-a — preko /proc/<pid>/cwd saznajemo u kom je folderu
    pid: u32,
}

impl Session {
    pub fn spawn(
        size: GridSize,
        cell: (u16, u16),
        working_directory: Option<PathBuf>,
        shell: Option<String>,
        config: term::Config,
        sink: impl Fn(TermEvent) + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        // Postavlja TERM=xterm-256color, COLORTERM=truecolor itd.
        tty::setup_env();

        let sender_slot = Arc::new(std::sync::OnceLock::new());
        let listener = Listener { sink: Arc::new(sink), sender: sender_slot.clone() };

        let term = Arc::new(FairMutex::new(Term::new(config, &size, listener.clone())));

        let options = tty::Options {
            // None = $SHELL ili shell iz /etc/passwd
            shell: shell.map(|cmd| {
                // "fish" ili "bash --login" -> program + argumenti
                let mut parts = cmd.split_whitespace().map(String::from);
                let program = parts.next().unwrap_or_default();
                tty::Shell::new(program, parts.collect())
            }),
            working_directory,
            drain_on_exit: true,
            env: Default::default(),
        };
        let pty = tty::new(&options, window_size(size, cell), 0)?;
        let pid = pty.child().id();

        let event_loop = EventLoop::new(term.clone(), listener, pty, true, false)?;
        let sender = event_loop.channel();
        let _ = sender_slot.set(event_loop.channel());
        event_loop.spawn();

        Ok(Self { term, sender, size, cell, pid })
    }

    /// Šalje bajtove shell-u (kucanje, paste...)
    pub fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        let _ = self.sender.send(Msg::Input(bytes.into()));
    }

    pub fn resize(&mut self, size: GridSize, cell: (u16, u16)) {
        if size == self.size && cell == self.cell {
            return;
        }
        self.size = size;
        self.cell = cell;
        self.term.lock().resize(size);
        let _ = self.sender.send(Msg::Resize(window_size(size, cell)));
    }

    /// Nova podešavanja (istorija, podrazumevani kursor) za postojeći terminal
    pub fn set_options(&self, config: term::Config) {
        self.term.lock().set_options(config);
    }

    /// Trenutni folder shell-a (za "novi tab u istom folderu")
    pub fn cwd(&self) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{}/cwd", self.pid)).ok()
    }

    /// Da li u shell-u radi neki program (vim, ssh...) — za potvrdu pre zatvaranja.
    /// Poredi grupu procesa u prvom planu na terminalu sa samim shell-om.
    pub fn has_running_child(&self) -> bool {
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{}/stat", self.pid)) else {
            return false;
        };
        // Format: pid (ime) stanje ppid pgrp session tty_nr tpgid ...
        let Some(rest) = stat.rsplit_once(')').map(|(_, r)| r) else {
            return false;
        };
        let fields: Vec<&str> = rest.split_whitespace().collect();
        let (pgrp, tpgid) = (fields.get(2), fields.get(5));
        matches!((pgrp, tpgid), (Some(a), Some(b)) if a != b && *b != "-1")
    }

    pub fn shutdown(&self) {
        let _ = self.sender.send(Msg::Shutdown);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn window_size(size: GridSize, cell: (u16, u16)) -> WindowSize {
    WindowSize {
        num_cols: size.cols as u16,
        num_lines: size.lines as u16,
        cell_width: cell.0,
        cell_height: cell.1,
    }
}
