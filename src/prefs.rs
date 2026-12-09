//! Primena podešavanja, živo učitavanje configa i prozor Podešavanja.

use std::rc::Rc;
use std::time::Duration;

use alacritty_terminal::term;
use alacritty_terminal::vte::ansi::{CursorShape as TermShape, CursorStyle};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::{with_app, App};
use crate::config::{self, Config, CursorShape, RightClick, TabBarMode};
use crate::fonts;
use crate::theme::{parse_hex, to_slint, Theme};
use crate::themes;
use crate::{BarTheme, SettingsWindow, ThemeCard};

/// Prva stavka u listi fontova u Podešavanjima
const AUTO_FONT: &str = "(automatski)";

impl App {
    /// Podešavanja za alacritty_terminal (istorija, podrazumevani kursor)
    pub(crate) fn term_config(&self) -> term::Config {
        let shape = match self.config.cursor.shape {
            CursorShape::Block => TermShape::Block,
            CursorShape::Beam => TermShape::Beam,
            CursorShape::Underline => TermShape::Underline,
        };
        term::Config {
            scrolling_history: self.config.terminal.scrollback,
            default_cursor_style: CursorStyle { shape, blinking: self.config.cursor.blink },
            ..Default::default()
        }
    }

    /// Prvo učitavanje pri startu
    pub fn load_initial_config(&mut self) {
        match Config::load() {
            Ok(cfg) => self.config = cfg,
            Err(e) => self.show_error(&format!("Greška u podešavanjima, koristim podrazumevana.\n{e}")),
        }
        self.config_stamp = config::modified(&config::config_path());
        self.apply_config();
    }

    /// Primenjuje `self.config` na sve: temu, font, kursor, traku, terminale.
    pub fn apply_config(&mut self) {
        // Tema (ako ne postoji, prva ugrađena)
        let scheme = self
            .schemes
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(&self.config.theme))
            .or_else(|| {
                eprintln!("rterm: tema „{}“ ne postoji", self.config.theme);
                self.schemes.first()
            })
            .cloned();
        if let Some(scheme) = scheme {
            self.theme = Theme::from_scheme(&scheme);
        }
        self.apply_theme_colors();

        self.window.set_term_padding(self.config.window.padding.clamp(0.0, 40.0));

        let options = self.term_config();
        for session in self.all_sessions() {
            session.set_options(options.clone());
        }

        self.apply_font();
        self.sync_tabs();
        self.redraw();
        if self.dropdown {
            self.place_dropdown();
        }
    }

    fn apply_theme_colors(&self) {
        let t = &self.theme;
        let ui = t.ui();
        self.window.set_term_bg(to_slint(t.background));
        self.window.set_cursor_color(to_slint(t.cursor));
        self.window.set_scrollbar_color(to_slint(ui.scrollbar));
        self.apply_pane_colors();

        // Ista globalna paleta važi za glavni prozor i za Podešavanja
        let set = |g: BarTheme| {
            g.set_bar_bg(to_slint(ui.bar_bg));
            g.set_active_bg(to_slint(ui.active_bg));
            g.set_hover_bg(to_slint(ui.hover_bg));
            g.set_text(to_slint(ui.text));
            g.set_text_dim(to_slint(ui.text_dim));
            g.set_accent(to_slint(ui.accent));
            g.set_activity(to_slint(ui.activity));
            g.set_bell(to_slint(ui.bell));
        };
        set(self.window.global::<BarTheme>());
        if let Some(sw) = &self.settings {
            set(sw.global::<BarTheme>());
            sw.set_dark(t.is_dark());
        }
    }

    /// Font i veličina (uključujući privremeni zoom)
    pub(crate) fn apply_font(&mut self) {
        let family = fonts::resolve(&self.config.font.family);
        let size = (self.config.font.size + self.zoom).clamp(6.0, 72.0);
        self.window.set_font_family(family.into());
        self.window.set_font_size(size);
        // Nova veličina ćelije = novi broj kolona/redova
        self.resize_all();
    }

    pub(crate) fn show_error(&self, msg: &str) {
        eprintln!("rterm: {msg}");
        self.window.set_error_text(msg.into());
        let weak = self.window.as_weak();
        self.error_timer.start(slint::TimerMode::SingleShot, Duration::from_secs(8), move || {
            if let Some(w) = weak.upgrade() {
                w.set_error_text(SharedString::new());
            }
        });
    }

    /// Poziva se svake sekunde: ako je rterm.toml ili neka tema izmenjena spolja, učitaj ponovo.
    pub(crate) fn reload_if_changed(&mut self) {
        let themes_now = themes::dir_stamp();
        let themes_changed = themes_now != self.themes_stamp;
        if themes_changed {
            self.themes_stamp = themes_now;
            self.schemes = themes::load_all();
            self.fill_settings();
        }

        let stamp = config::modified(&config::config_path());
        let config_changed = stamp != self.config_stamp;
        if config_changed {
            self.config_stamp = stamp;
            match Config::load() {
                Ok(cfg) => {
                    // Ako su Podešavanja otvorena, "Otkaži" treba da vrati na ovu verziju
                    if self.settings_before.is_some() {
                        self.settings_before = Some(cfg.clone());
                    }
                    self.config = cfg;
                    self.window.set_error_text(SharedString::new());
                    self.fill_settings();
                }
                Err(e) => {
                    self.show_error(&format!("Greška u podešavanjima — izmena nije primenjena.\n{e}"));
                    return;
                }
            }
        }

        if themes_changed || config_changed {
            self.apply_config();
        }
    }

    // ------------------------------------------------------------ prozor Podešavanja

    pub fn open_settings(&mut self) {
        if let Some(sw) = &self.settings {
            let _ = sw.show();
            return;
        }
        let sw = match SettingsWindow::new() {
            Ok(w) => w,
            Err(e) => {
                self.show_error(&format!("Ne mogu da otvorim Podešavanja: {e}"));
                return;
            }
        };

        sw.on_changed(|| with_app(|app| app.settings_changed()));
        sw.on_save(|| with_app(|app| app.settings_save()));
        sw.on_cancel(|| with_app(|app| app.settings_cancel()));
        sw.on_reset_defaults(|| with_app(|app| app.settings_reset()));
        sw.on_open_config(|| {
            let path = config::config_path();
            if let Err(e) = std::process::Command::new("xdg-open").arg(&path).spawn() {
                with_app(|app| app.show_error(&format!("xdg-open nije uspeo: {e}")));
            }
        });
        // Zatvaranje prozora (X) = Otkaži
        sw.window().on_close_requested(|| {
            with_app(|app| app.settings_cancel());
            slint::CloseRequestResponse::HideWindow
        });

        if self.fonts.is_empty() {
            self.fonts = fonts::list_mono();
        }
        self.settings_before = Some(self.config.clone());
        self.settings = Some(sw);
        self.fill_settings();
        self.apply_theme_colors();
        if let Some(sw) = &self.settings {
            let _ = sw.show();
        }
    }

    /// Upisuje trenutni config u kontrole prozora Podešavanja
    fn fill_settings(&self) {
        let Some(sw) = &self.settings else { return };
        let cfg = &self.config;

        let cards: Vec<ThemeCard> = self
            .schemes
            .iter()
            .map(|s| {
                let c = |v: &str| parse_hex(v).map(to_slint).unwrap_or_default();
                ThemeCard {
                    name: s.name.clone().into(),
                    background: c(&s.background),
                    foreground: c(&s.foreground),
                    colors: ModelRc::new(VecModel::from(
                        s.normal.iter().skip(1).chain(s.bright.iter().take(1)).map(|v| c(v)).collect::<Vec<_>>(),
                    )),
                }
            })
            .collect();
        sw.set_themes(ModelRc::new(VecModel::from(cards)));
        let ti = self.schemes.iter().position(|s| s.name.eq_ignore_ascii_case(&cfg.theme)).unwrap_or(0);
        sw.set_theme_index(ti as i32);

        let mut fonts: Vec<SharedString> = vec![AUTO_FONT.into()];
        fonts.extend(self.fonts.iter().map(|f| SharedString::from(f.as_str())));
        let fi = self.fonts.iter().position(|f| f == &cfg.font.family).map(|i| i + 1).unwrap_or(0);
        sw.set_fonts(ModelRc::from(Rc::new(VecModel::from(fonts))));
        sw.set_font_index(fi as i32);
        sw.set_font_size(cfg.font.size.round() as i32);

        sw.set_cursor_index(match cfg.cursor.shape {
            CursorShape::Block => 0,
            CursorShape::Beam => 1,
            CursorShape::Underline => 2,
        });
        sw.set_blink(cfg.cursor.blink);
        sw.set_scrollback(cfg.terminal.scrollback as i32);
        sw.set_shell(cfg.terminal.shell.clone().into());
        sw.set_tabbar_index(if cfg.window.tab_bar == TabBarMode::Always { 0 } else { 1 });
        sw.set_confirm_close(cfg.window.confirm_close);
        sw.set_text_padding(cfg.window.padding.round() as i32);
        sw.set_right_click_index(match cfg.mouse.right_click {
            RightClick::CopyPaste => 0,
            RightClick::Paste => 1,
            RightClick::None => 2,
        });
        sw.set_dropdown_width(cfg.dropdown.width as i32);
        sw.set_dropdown_height(cfg.dropdown.height as i32);
        sw.set_config_path(config::config_path().display().to_string().into());
    }

    /// Čita kontrole iz prozora Podešavanja u config
    fn read_settings(&self) -> Option<Config> {
        let sw = self.settings.as_ref()?;
        let mut cfg = self.config.clone();
        if let Some(s) = self.schemes.get(sw.get_theme_index() as usize) {
            cfg.theme = s.name.clone();
        }
        cfg.font.family = match sw.get_font_index() {
            i if i > 0 => self.fonts.get(i as usize - 1).cloned().unwrap_or_default(),
            _ => String::new(),
        };
        cfg.font.size = sw.get_font_size() as f32;
        cfg.cursor.shape = match sw.get_cursor_index() {
            1 => CursorShape::Beam,
            2 => CursorShape::Underline,
            _ => CursorShape::Block,
        };
        cfg.cursor.blink = sw.get_blink();
        cfg.terminal.scrollback = sw.get_scrollback().max(0) as usize;
        cfg.terminal.shell = sw.get_shell().trim().to_string();
        cfg.window.tab_bar = if sw.get_tabbar_index() == 0 { TabBarMode::Always } else { TabBarMode::Auto };
        cfg.window.confirm_close = sw.get_confirm_close();
        cfg.window.padding = sw.get_text_padding() as f32;
        cfg.mouse.right_click = match sw.get_right_click_index() {
            1 => RightClick::Paste,
            2 => RightClick::None,
            _ => RightClick::CopyPaste,
        };
        cfg.dropdown.width = sw.get_dropdown_width().clamp(20, 100) as u32;
        cfg.dropdown.height = sw.get_dropdown_height().clamp(10, 100) as u32;
        Some(cfg)
    }

    /// Pregled uživo: svaka izmena u prozoru se odmah primenjuje (ali ne čuva)
    fn settings_changed(&mut self) {
        if let Some(cfg) = self.read_settings()
            && cfg != self.config
        {
            self.config = cfg;
            self.apply_config();
        }
    }

    fn settings_save(&mut self) {
        self.settings_changed();
        match self.config.save() {
            Ok(()) => {
                // Naš upis ne treba da izazove ponovno učitavanje
                self.config_stamp = config::modified(&config::config_path());
                self.settings_before = None;
                self.close_settings();
            }
            Err(e) => self.show_error(&format!("Čuvanje nije uspelo: {e}")),
        }
    }

    fn settings_cancel(&mut self) {
        if let Some(before) = self.settings_before.take()
            && before != self.config
        {
            self.config = before;
            self.apply_config();
        }
        self.close_settings();
    }

    /// Vraća kontrole na podrazumevane vrednosti (pregled uživo; čuva se tek na "Sačuvaj")
    fn settings_reset(&mut self) {
        self.config = Config::default();
        self.apply_config();
        self.fill_settings();
    }

    fn close_settings(&mut self) {
        if let Some(sw) = self.settings.take() {
            let _ = sw.hide();
        }
        self.window.invoke_focus_terminal();
    }
}
