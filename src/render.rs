//! Pretvara stanje terminala u listu "run"-ova za Slint.
//!
//! Umesto elementa po ćeliji, susedne ćelije istog stila spajamo u jedan run,
//! pa Slint crta desetine elemenata po redu umesto stotina.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vte::ansi::{CursorShape, Rgb};

use crate::terminal::Listener;
use alacritty_terminal::term::search::Match;

use crate::theme::{dim, mix, to_slint, Theme};
use crate::Run;

#[derive(PartialEq, Clone, Copy)]
struct Style {
    fg: Rgb,
    bg: Rgb,
    bold: bool,
    italic: bool,
    underline: bool,
}

pub struct Frame {
    pub runs: Vec<Run>,
    pub cursor: Option<(i32, i32)>,
    /// Koliko smo skrolovali u istoriju (0 = dno)
    pub display_offset: usize,
    /// Ukupno linija u istoriji iznad ekrana
    pub history: usize,
    /// 0 blok, 1 linija, 2 podvlaka (program može da ga promeni sekvencom DECSCUSR)
    pub cursor_shape: i32,
    pub cursor_blinking: bool,
}

/// Pogoci pretrage za isticanje: svi vidljivi + trenutni (jače istaknut)
#[derive(Default)]
pub struct Highlights<'a> {
    pub all: &'a [Match],
    pub current: Option<&'a Match>,
    /// Link ispod miša (Ctrl) — podvlači se
    pub link: Option<&'a Match>,
}

pub fn build_frame(term: &Term<Listener>, theme: &Theme, hl: Highlights) -> Frame {
    let ui = theme.ui();
    let match_bg = mix(theme.background, ui.activity, 0.45);
    let mut next_match = 0usize;
    let content = term.renderable_content();
    let offset = content.display_offset as i32;
    let colors = content.colors;
    let selection = content.selection;

    let mut runs: Vec<Run> = Vec::new();
    let mut cur: Option<(Style, i32, i32, i32, String)> = None; // stil, red, kolona, dužina, tekst

    let flush = |runs: &mut Vec<Run>, cur: &mut Option<(Style, i32, i32, i32, String)>| {
        if let Some((st, row, col, len, text)) = cur.take() {
            let has_bg = st.bg != theme.background;
            // Run od samih razmaka sa default pozadinom ne treba crtati
            if has_bg || st.underline || !text.trim().is_empty() {
                runs.push(Run {
                    col,
                    row,
                    len,
                    text: text.into(),
                    fg: to_slint(st.fg),
                    bg: to_slint(st.bg),
                    has_bg,
                    bold: st.bold,
                    italic: st.italic,
                    underline: st.underline,
                });
            }
        }
    };

    for indexed in content.display_iter {
        let cell = indexed.cell;
        let row = indexed.point.line.0 + offset;
        let col = indexed.point.column.0 as i32;

        // Desna polovina širokog znaka (CJK, emoji) — već je pokrivena levom
        if cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
            continue;
        }

        let mut fg = theme.resolve(cell.fg, colors);
        let mut bg = theme.resolve(cell.bg, colors);
        if cell.flags.contains(Flags::INVERSE) {
            std::mem::swap(&mut fg, &mut bg);
        }
        if cell.flags.contains(Flags::DIM) {
            fg = dim(fg);
        }
        if cell.flags.contains(Flags::HIDDEN) {
            fg = bg;
        }
        if selection.is_some_and(|s| s.contains(indexed.point)) {
            bg = theme.selection;
        }
        if hl.current.is_some_and(|m| m.contains(&indexed.point)) {
            bg = ui.activity;
            fg = theme.background;
        } else {
            // Ćelije i pogoci su poređani istim redom — pokazivač samo ide napred
            while next_match < hl.all.len() && *hl.all[next_match].end() < indexed.point {
                next_match += 1;
            }
            if hl.all.get(next_match).is_some_and(|m| *m.start() <= indexed.point) {
                bg = match_bg;
            }
        }

        let style = Style {
            fg,
            bg,
            bold: cell.flags.contains(Flags::BOLD),
            italic: cell.flags.contains(Flags::ITALIC),
            underline: cell.flags.intersects(Flags::ALL_UNDERLINES)
                || hl.link.is_some_and(|m| m.contains(&indexed.point)),
        };

        let wide = cell.flags.contains(Flags::WIDE_CHAR);
        let width = if wide { 2 } else { 1 };

        let mut text = String::new();
        text.push(if cell.c == '\t' { ' ' } else { cell.c });
        for z in cell.zerowidth().into_iter().flatten() {
            text.push(*z);
        }

        // Široke znakove držimo u zasebnom run-u da ne pomere ostatak reda
        let can_extend = !wide
            && matches!(&cur, Some((st, r, c, l, _)) if *st == style && *r == row && c + l == col);

        if can_extend {
            if let Some((_, _, _, len, t)) = cur.as_mut() {
                t.push_str(&text);
                *len += 1;
            }
        } else {
            flush(&mut runs, &mut cur);
            cur = Some((style, row, col, width, text));
            if wide {
                flush(&mut runs, &mut cur);
            }
        }
    }
    flush(&mut runs, &mut cur);

    let show = content.mode.contains(TermMode::SHOW_CURSOR)
        && content.cursor.shape != CursorShape::Hidden;
    let cursor_row = content.cursor.point.line.0 + offset;
    let lines = term.grid().screen_lines() as i32;
    // Kursor se ne crta kad je skrolovan van ekrana
    let cursor = (show && cursor_row < lines)
        .then(|| (content.cursor.point.column.0 as i32, cursor_row));

    let cursor_shape = match content.cursor.shape {
        CursorShape::Beam => 1,
        CursorShape::Underline => 2,
        _ => 0,
    };

    Frame {
        runs,
        cursor,
        display_offset: offset as usize,
        history: term.grid().history_size(),
        cursor_shape,
        cursor_blinking: term.cursor_style().blinking,
    }
}
