//! Klikabilni linkovi: URL-ovi u tekstu i OSC 8 hiperlinkovi.
//!
//! Drži Ctrl i pređi mišem preko linka — podvuče se; Ctrl+klik ga otvara.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Boundary, Direction, Point};
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};
use alacritty_terminal::term::Term;

use crate::terminal::Listener;

/// Šeme koje prepoznajemo u tekstu (i jedine koje otvaramo)
const SCHEMES: &[&str] = &["https://", "http://", "ftp://", "file://", "mailto:", "ssh://", "git://", "gemini://"];

const URL_REGEX: &str =
    r#"(?:https?://|ftp://|file://|mailto:|ssh://|git://|gemini://)[^\s<>"'`{}|\\^\x00-\x1f\x7f]+"#;

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    /// Ćelije koje link zauzima (za podvlačenje)
    pub range: Match,
    pub uri: String,
}

pub struct LinkFinder {
    regex: RegexSearch,
}

impl LinkFinder {
    pub fn new() -> Self {
        Self { regex: RegexSearch::new(URL_REGEX).expect("URL regex je ispravan") }
    }

    /// Link ispod tačke, ako postoji
    pub fn at(&mut self, term: &Term<Listener>, point: Point) -> Option<Link> {
        osc8_at(term, point).or_else(|| self.url_at(term, point))
    }

    /// URL u tekstu: traži se kroz celu logičku liniju (i preko preloma)
    fn url_at(&mut self, term: &Term<Listener>, point: Point) -> Option<Link> {
        let start = term.line_search_left(point);
        let end = term.line_search_right(point);
        let m = RegexIter::new(start, end, Direction::Right, term, &mut self.regex)
            .find(|m| m.contains(&point))?;

        let raw = term.bounds_to_string(*m.start(), *m.end());
        let uri = trim_url(&raw);
        let trimmed = raw.chars().count() - uri.chars().count();
        let end = m.end().sub(term, Boundary::Grid, trimmed);
        // Tačka je možda bila na odsečenoj interpunkciji
        if point > end {
            return None;
        }
        Some(Link { range: *m.start()..=end, uri })
    }
}

/// OSC 8: program je sam označio link (ls --hyperlink, gcc, systemd...)
fn osc8_at(term: &Term<Listener>, point: Point) -> Option<Link> {
    let grid = term.grid();
    let link = grid[point].hyperlink()?;
    let same = |p: Point| grid[p].hyperlink().is_some_and(|h| h.id() == link.id() && h.uri() == link.uri());

    // Proširi levo/desno kroz susedne ćelije sa istim linkom (u istom redu)
    let mut start = point;
    while start.column.0 > 0 && same(Point::new(start.line, start.column - 1)) {
        start.column -= 1;
    }
    let mut end = point;
    while end.column < term.last_column() && same(Point::new(end.line, end.column + 1)) {
        end.column += 1;
    }
    Some(Link { range: start..=end, uri: link.uri().to_string() })
}

/// Skida interpunkciju koja obično nije deo linka: "vidi https://x.rs/a)." -> "https://x.rs/a"
fn trim_url(s: &str) -> String {
    let mut url = s.to_string();
    loop {
        let Some(last) = url.chars().last() else { break };
        let unbalanced = |open: char, close: char| {
            last == close && url.matches(close).count() > url.matches(open).count()
        };
        if ".,;:!?'\"".contains(last) || unbalanced('(', ')') || unbalanced('[', ']') {
            url.pop();
        } else {
            break;
        }
    }
    url
}

/// Otvara link u podrazumevanom programu (pregledač, mail klijent...).
pub fn open(uri: &str) -> Result<(), String> {
    // Iz terminala može stići bilo šta — otvaramo samo poznate šeme
    if !SCHEMES.iter().any(|s| uri.starts_with(s)) {
        return Err(format!("nepoznata vrsta linka: {uri}"));
    }
    let mut child = std::process::Command::new("xdg-open")
        .arg(uri)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("xdg-open nije uspeo: {e}"))?;
    // Sačekaj u pozadini da ne ostane "zombi" proces
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_punctuation() {
        assert_eq!(trim_url("https://x.rs/a)."), "https://x.rs/a");
        assert_eq!(trim_url("https://en.wikipedia.org/wiki/Rust_(jezik)"), "https://en.wikipedia.org/wiki/Rust_(jezik)");
        assert_eq!(trim_url("https://example.com,"), "https://example.com");
    }

    #[test]
    fn opens_only_known_schemes() {
        assert!(open("javascript:alert(1)").is_err());
    }
}
