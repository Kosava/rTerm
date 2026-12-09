//! Pretraga kroz ekran i istoriju jednog panela (Ctrl+Shift+F).

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Direction, Line, Point};
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};
use alacritty_terminal::term::Term;

use crate::terminal::Listener;

/// Najviše pogodaka koje brojimo (da ogromna istorija ne uspori kucanje)
const MAX_MATCHES: usize = 10_000;

pub struct Search {
    /// Panel u kome se traži
    pub pane: u64,
    pub query: String,
    /// Razlikuj velika i mala slova (inače: samo ako upit ima veliko slovo)
    pub case_sensitive: bool,
    /// Upit je regularni izraz (inače običan tekst)
    pub regex_mode: bool,
    regex: Option<RegexSearch>,
    pub error: bool,
    matches: Vec<Match>,
    current: Option<usize>,
}

impl Search {
    pub fn new(pane: u64) -> Self {
        Self {
            pane,
            query: String::new(),
            case_sensitive: false,
            regex_mode: false,
            regex: None,
            error: false,
            matches: Vec::new(),
            current: None,
        }
    }

    /// Pravi regex iz upita. Običan tekst se "escape"-uje.
    pub fn compile(&mut self) {
        self.matches.clear();
        self.current = None;
        self.error = false;
        if self.query.is_empty() {
            self.regex = None;
            return;
        }
        let body = if self.regex_mode { self.query.clone() } else { escape(&self.query) };
        // "Pametna" velika/mala slova: neosetljivo dok upit nema veliko slovo
        let insensitive = !self.case_sensitive && !self.query.chars().any(char::is_uppercase);
        let pattern = if insensitive { format!("(?i){body}") } else { body };
        match RegexSearch::new(&pattern) {
            Ok(r) => self.regex = Some(r),
            Err(_) => {
                self.regex = None;
                self.error = true;
            }
        }
    }

    pub fn active(&self) -> bool {
        self.regex.is_some()
    }

    /// Svi pogoci u celoj istoriji, od najstarijeg ka najnovijem
    fn collect(&mut self, term: &Term<Listener>) {
        self.matches.clear();
        let Some(regex) = self.regex.as_mut() else { return };
        let start = Point::new(term.topmost_line(), Column(0));
        let end = Point::new(term.bottommost_line(), term.last_column());
        self.matches.extend(RegexIter::new(start, end, Direction::Right, term, regex).take(MAX_MATCHES));
    }

    /// Prvi skok posle promene upita: najnoviji pogodak (najbliži dnu)
    pub fn jump_first(&mut self, term: &mut Term<Listener>) {
        self.collect(term);
        self.current = self.matches.len().checked_sub(1);
        self.reveal(term);
    }

    /// `up` = ka starijim linijama (Enter), inače ka novijim (Shift+Enter). Kruži.
    pub fn step(&mut self, term: &mut Term<Listener>, up: bool) {
        // Položaj prethodnog pogotka (pre ponovnog skupljanja — linije se pomeraju sa izlazom)
        let prev = self.current.and_then(|i| self.matches.get(i)).map(|m| *m.start());
        self.collect(term);
        let n = self.matches.len();
        if n == 0 {
            self.current = None;
            return;
        }
        self.current = Some(match prev {
            None => n - 1,
            Some(p) if up => self.matches.iter().rposition(|m| *m.start() < p).unwrap_or(n - 1),
            Some(p) => self.matches.iter().position(|m| *m.start() > p).unwrap_or(0),
        });
        self.reveal(term);
    }

    /// Skroluje tako da se trenutni pogodak vidi
    fn reveal(&self, term: &mut Term<Listener>) {
        if let Some(m) = self.current_match() {
            term.scroll_to_point(*m.start());
            // Ne ostavljaj pogodak u prva 3 reda — tu je traka za pretragu
            let row = m.start().line.0 + term.grid().display_offset() as i32;
            if row < 3 {
                term.scroll_display(alacritty_terminal::grid::Scroll::Delta(3 - row));
            }
        }
    }

    pub fn current_match(&self) -> Option<&Match> {
        self.current.and_then(|i| self.matches.get(i))
    }

    /// "3/17" za brojač u traci
    pub fn counter(&self) -> String {
        if self.error {
            return "greška".into();
        }
        if self.query.is_empty() {
            return String::new();
        }
        match (self.current, self.matches.len()) {
            (_, 0) => "0/0".into(),
            (Some(i), n) if n >= MAX_MATCHES => format!("{}/{n}+", i + 1),
            (Some(i), n) => format!("{}/{n}", i + 1),
            (None, n) => format!("–/{n}"),
        }
    }

    /// Pogoci na trenutno vidljivom delu ekrana (za isticanje)
    pub fn visible(&mut self, term: &Term<Listener>) -> Vec<Match> {
        let Some(regex) = self.regex.as_mut() else { return Vec::new() };
        let offset = term.grid().display_offset() as i32;
        let start = Point::new(Line(-offset), Column(0));
        let end = Point::new(Line(term.screen_lines() as i32 - 1 - offset), term.last_column());
        RegexIter::new(start, end, Direction::Right, term, regex).take(2_000).collect()
    }
}

/// Escape za regex: običan tekst se traži doslovno
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for c in s.chars() {
        if "\\.+*?()|[]{}^$#&-~".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
