//! Stanje aplikacije na UI thread-u: prozor, tabovi, paneli, clipboard, miš.
//!
//! Tab sadrži jedan ili više panela (split). Svaki panel je zaseban terminal
//! (PTY + shell) sa svojim modelom za crtanje.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::TermMode;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::clipboard::{Clipboard, Kind};
use crate::config::{Config, RightClick, TabBarMode};
use crate::layout::{self, Dir, DividerInfo, Node, Rect};
use crate::links::{self, Link, LinkFinder};
use crate::mouse::{self, Action, Button, Mods};
use crate::render::{self, Highlights};
use crate::search::Search;
use crate::terminal::{GridSize, Session, TermEvent};
use crate::theme::{mix, to_slint, Theme};
use crate::themes::{self, Scheme};
use crate::{input, Divider, MainWindow, PaneView, Run, SettingsWindow, TabInfo};

/// Razmak između klikova koji se još broji kao dupli/trostruki klik
const MULTI_CLICK: Duration = Duration::from_millis(400);
/// Koliko piksela Slint prijavi za jedan klik točkića
const WHEEL_NOTCH: f32 = 60.0;
/// Korak za Alt+Shift+strelica (deo širine/visine)
const GROW_STEP: f32 = 0.05;

thread_local! {
    /// Jedina instanca aplikacije; živi na UI thread-u.
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn install(app: App) {
    APP.with(|a| *a.borrow_mut() = Some(app));
}

/// Pristup aplikaciji iz Slint callback-a i događaja.
pub fn with_app<R: Default>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|a| match a.try_borrow_mut() {
        Ok(mut app) => app.as_mut().map(f).unwrap_or_default(),
        // Ne bi trebalo da se desi: Slint "changed" handleri se izvršavaju odloženo
        Err(_) => {
            eprintln!("rterm: ugnježden poziv aplikacije, preskačem");
            R::default()
        }
    })
}

/// Pravi "sink" za događaje jednog panela. Poziva se iz PTY thread-a,
/// pa sve prosleđuje na UI thread preko `invoke_from_event_loop`.
fn event_sink(pane: u64) -> impl Fn(TermEvent) + Send + Sync + 'static {
    // Više Wakeup-a za redom spajamo u jedno crtanje
    let pending = Arc::new(AtomicBool::new(false));
    move |ev: TermEvent| {
        let on_ui = |f: Box<dyn FnOnce(&mut App) + Send>| {
            let _ = slint::invoke_from_event_loop(move || with_app(f));
        };
        match ev {
            TermEvent::Redraw => {
                if !pending.swap(true, Ordering::AcqRel) {
                    let pending = pending.clone();
                    on_ui(Box::new(move |app| {
                        pending.store(false, Ordering::Release);
                        app.on_output(pane);
                    }));
                }
            }
            TermEvent::Title(title) => on_ui(Box::new(move |app| app.set_auto_title(pane, title))),
            TermEvent::Bell => on_ui(Box::new(move |app| app.on_bell(pane))),
            TermEvent::Exited => on_ui(Box::new(move |app| app.remove_pane(pane))),
            TermEvent::ClipboardStore(kind, text) => {
                on_ui(Box::new(move |app| app.clipboard.set(kind, text)))
            }
            TermEvent::ClipboardLoad(kind, format) => on_ui(Box::new(move |app| {
                let text = app.clipboard.get(kind).unwrap_or_default();
                if let Some(p) = app.find_pane(pane) {
                    p.session.write(format(&text).into_bytes());
                }
            })),
        }
    }
}

/// Jedan terminal unutar taba
pub struct Pane {
    pub id: u64,
    pub session: Session,
    /// Naslov koji je postavio program (OSC 0/2)
    auto_title: Option<String>,
    /// Folder shell-a — rezervni naslov kad program ne postavi svoj
    cwd_title: String,
    /// Run-ovi teksta za Slint (isti model živi dok panel postoji)
    runs: Rc<VecModel<Run>>,
    /// Položaj u površini za terminale (računa ga layout)
    rect: Rect,
}

impl Pane {
    fn label(&self) -> String {
        self.auto_title.clone().unwrap_or_else(|| self.cwd_title.clone())
    }

    fn refresh_cwd_title(&mut self) -> bool {
        let title = match self.session.cwd() {
            Some(p) => short_path(&p),
            None => "shell".into(),
        };
        let changed = title != self.cwd_title;
        self.cwd_title = title;
        changed
    }
}

pub struct Tab {
    pub id: u64,
    /// Stablo podela; listovi su ID-jevi panela
    root: Node,
    pub panes: Vec<Pane>,
    /// Panel koji prima tastaturu
    pub focused: u64,
    /// Aktivni panel uvećan preko celog taba (Ctrl+Shift+Z)
    zoomed: bool,
    /// Naslov koji je korisnik upisao (ima prednost)
    custom_title: Option<String>,
    /// Novi izlaz dok tab nije aktivan
    activity: bool,
    bell: bool,
}

impl Tab {
    pub fn label(&self) -> String {
        let base = self
            .custom_title
            .clone()
            .or_else(|| self.focused_pane().map(Pane::label))
            .unwrap_or_default();
        let mut label = if self.zoomed { format!("▣ {base}") } else { base };
        if self.panes.len() > 1 {
            label.push_str(&format!("  [{}]", self.panes.len()));
        }
        label
    }

    fn pane(&self, id: u64) -> Option<&Pane> {
        self.panes.iter().find(|p| p.id == id)
    }

    fn pane_mut(&mut self, id: u64) -> Option<&mut Pane> {
        self.panes.iter_mut().find(|p| p.id == id)
    }

    fn focused_pane(&self) -> Option<&Pane> {
        self.pane(self.focused)
    }

    fn busy_panes(&self) -> usize {
        self.panes.iter().filter(|p| p.session.has_running_child()).count()
    }
}

/// Menja model na mestu kad je broj redova isti. `set_vec` bi iznova napravio
/// elemente u Slint-u, pa bi se npr. prekinulo prevlačenje razdelnika.
fn update_model<T: Clone + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    if model.row_count() == rows.len() {
        for (i, row) in rows.into_iter().enumerate() {
            model.set_row_data(i, row);
        }
    } else {
        model.set_vec(rows);
    }
}

/// "/home/alen/projekti/rterm" -> "~/projekti/rterm"
fn short_path(p: &std::path::Path) -> String {
    let s = p.to_string_lossy().to_string();
    match std::env::var("HOME") {
        Ok(home) if s == home => "~".into(),
        Ok(home) if s.starts_with(&(home.clone() + "/")) => format!("~{}", &s[home.len()..]),
        _ => s,
    }
}

/// Šta čeka potvrdu u dijalogu "zatvori iako program radi?"
#[derive(Clone, Copy, PartialEq, Eq)]
enum PendingClose {
    Pane(u64),
    Tab(u64),
    Window,
}

pub struct App {
    pub window: MainWindow,
    pub tabs: Vec<Tab>,
    pub active: usize,
    next_id: u64,
    pub theme: Theme,
    tab_model: Rc<VecModel<TabInfo>>,
    /// Paneli aktivnog taba za Slint; redosled = `pane_rows`
    pane_model: Rc<VecModel<PaneView>>,
    pane_rows: Vec<u64>,
    divider_model: Rc<VecModel<Divider>>,
    dividers: Vec<DividerInfo>,
    pub clipboard: Clipboard,
    pending_close: Option<PendingClose>,
    search: RefCell<Option<Search>>,
    links: LinkFinder,
    /// Pokrenut sa --dropdown
    pub dropdown: bool,
    dropdown_visible: bool,
    /// Link ispod miša dok se drži Ctrl: (panel, link)
    hover_link: Option<(u64, Link)>,

    // --- podešavanja (vidi prefs.rs)
    /// Podešavanja koja su trenutno primenjena (uključujući pregled uživo)
    pub(crate) config: Config,
    /// Vreme izmene rterm.toml i foldera tema — za živo učitavanje
    pub(crate) config_stamp: Option<SystemTime>,
    pub(crate) themes_stamp: Option<SystemTime>,
    pub(crate) schemes: Vec<Scheme>,
    pub(crate) fonts: Vec<String>,
    pub(crate) settings: Option<SettingsWindow>,
    /// Config pre otvaranja Podešavanja — za "Otkaži"
    pub(crate) settings_before: Option<Config>,
    /// Privremeno uvećanje fonta (Ctrl+= / Ctrl+-), ne čuva se
    pub(crate) zoom: f32,
    pub(crate) blink_timer: slint::Timer,
    pub(crate) error_timer: slint::Timer,

    /// Ostatak skrolovanja manji od jedne linije (touchpad šalje sitne pomake)
    scroll_acc: f32,
    /// Levi taster drži selekciju u toku
    selecting: bool,
    /// Dugme koje je pritisnuto dok program prima miš
    reported_button: Option<Button>,
    /// Poslednja ćelija prijavljena programu (da ne šaljemo isto više puta)
    last_reported_cell: Option<(usize, usize)>,
    /// Ćelija ispod miša (za točkić u mouse režimu)
    hover_cell: (usize, usize),
    last_click: Option<(Instant, Point)>,
    click_count: u8,
}

impl App {
    pub fn new(window: MainWindow, tab_model: Rc<VecModel<TabInfo>>) -> Self {
        let schemes = themes::load_all();
        let theme = Theme::from_scheme(&schemes[0]);
        let pane_model = Rc::new(VecModel::<PaneView>::default());
        let divider_model = Rc::new(VecModel::<Divider>::default());
        window.set_panes(ModelRc::from(pane_model.clone()));
        window.set_dividers(ModelRc::from(divider_model.clone()));
        Self {
            window,
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            theme,
            tab_model,
            pane_model,
            pane_rows: Vec::new(),
            divider_model,
            dividers: Vec::new(),
            clipboard: Clipboard::new(),
            pending_close: None,
            search: RefCell::new(None),
            links: LinkFinder::new(),
            dropdown: false,
            dropdown_visible: false,
            hover_link: None,
            config: Config::default(),
            config_stamp: None,
            themes_stamp: themes::dir_stamp(),
            schemes,
            fonts: Vec::new(),
            settings: None,
            settings_before: None,
            zoom: 0.0,
            blink_timer: slint::Timer::default(),
            error_timer: slint::Timer::default(),
            scroll_acc: 0.0,
            selecting: false,
            reported_button: None,
            last_reported_cell: None,
            hover_cell: (0, 0),
            last_click: None,
            click_count: 0,
        }
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn active_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    /// Panel sa datim ID-jem u bilo kom tabu
    pub(crate) fn find_pane(&self, id: u64) -> Option<&Pane> {
        self.tabs.iter().find_map(|t| t.pane(id))
    }

    fn tab_of_pane(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.pane(id).is_some())
    }

    /// Svi paneli svih tabova (za primenu podešavanja)
    pub(crate) fn all_sessions(&self) -> impl Iterator<Item = &Session> {
        self.tabs.iter().flat_map(|t| t.panes.iter().map(|p| &p.session))
    }

    fn focused_id(&self) -> u64 {
        self.active_tab().map(|t| t.focused).unwrap_or(0)
    }

    /// Sesija aktivnog panela u aktivnom tabu
    fn session(&self) -> &Session {
        let tab = &self.tabs[self.active];
        &tab.focused_pane().expect("aktivni panel postoji").session
    }

    fn focused_rect(&self) -> Rect {
        self.active_tab().and_then(|t| t.focused_pane()).map(|p| p.rect).unwrap_or_default()
    }

    // ---------------------------------------------------------------- crtanje

    /// Crta sve panele aktivnog taba
    pub fn redraw(&self) {
        let Some(tab) = self.active_tab() else { return };
        for p in &tab.panes {
            self.redraw_pane(p.id);
        }
    }

    fn redraw_focused(&self) {
        self.redraw_pane(self.focused_id());
    }

    /// Crta jedan panel (ako je u aktivnom tabu i vidljiv)
    fn redraw_pane(&self, id: u64) {
        let Some(row) = self.pane_rows.iter().position(|&p| p == id) else { return };
        let Some(tab) = self.active_tab() else { return };
        let Some(pane) = tab.pane(id) else { return };

        let link = self.hover_link.as_ref().filter(|(p, _)| *p == id).map(|(_, l)| &l.range);
        let frame = {
            let term = pane.session.term.lock();
            let mut search = self.search.borrow_mut();
            match search.as_mut().filter(|s| s.pane == id && s.active()) {
                Some(s) => {
                    let all = s.visible(&term);
                    let current = s.current_match().cloned();
                    render::build_frame(&term, &self.theme, Highlights { all: &all, current: current.as_ref(), link })
                }
                None => render::build_frame(&term, &self.theme, Highlights { link, ..Default::default() }),
            }
        };
        pane.runs.set_vec(frame.runs);

        let focused = tab.focused == id;
        let (col, row_c) = frame.cursor.unwrap_or((0, 0));
        self.pane_model.set_row_data(
            row,
            PaneView {
                id: id as i32,
                x: pane.rect.x,
                y: pane.rect.y,
                width: pane.rect.w,
                height: pane.rect.h,
                runs: ModelRc::from(pane.runs.clone()),
                cursor_col: col,
                cursor_row: row_c,
                cursor_visible: frame.cursor.is_some(),
                cursor_shape: frame.cursor_shape,
                history: frame.history as i32,
                offset: frame.display_offset as i32,
                focused,
                link_hover: link.is_some(),
            },
        );
        if focused {
            self.set_blinking(frame.cursor_blinking && self.config.cursor.blink);
        }
    }

    /// Uključuje/isključuje treptanje kursora (tajmer na UI thread-u)
    fn set_blinking(&self, on: bool) {
        if on && !self.blink_timer.running() {
            let weak = self.window.as_weak();
            self.blink_timer.start(slint::TimerMode::Repeated, Duration::from_millis(530), move || {
                if let Some(w) = weak.upgrade() {
                    w.set_cursor_blink_on(!w.get_cursor_blink_on());
                }
            });
        } else if !on {
            self.blink_timer.stop();
            self.window.set_cursor_blink_on(true);
        }
    }

    /// Kursor se vidi odmah posle kucanja (treptanje kreće iz početka)
    fn wake_cursor(&self) {
        self.window.set_cursor_blink_on(true);
        if self.blink_timer.running() {
            self.blink_timer.restart();
        }
    }

    fn cell(&self) -> (f32, f32) {
        (self.window.get_cell_width().max(1.0), self.window.get_cell_height().max(1.0))
    }

    /// Kolone/redovi koji staju u pravougaonik
    fn grid_for(&self, rect: Rect) -> (GridSize, (u16, u16)) {
        let (cw, ch) = self.cell();
        let cols = (rect.w / cw).floor().max(2.0) as usize;
        let lines = (rect.h / ch).floor().max(1.0) as usize;
        (GridSize { cols, lines }, (cw.round() as u16, ch.round() as u16))
    }

    fn area_rect(&self) -> Rect {
        Rect { x: 0.0, y: 0.0, w: self.window.get_area_width(), h: self.window.get_area_height() }
    }

    /// Razmak između panela
    fn gap(&self) -> f32 {
        (self.config.window.padding * 2.0).clamp(6.0, 24.0)
    }

    fn mode(&self) -> TermMode {
        *self.session().term.lock().mode()
    }

    // ---------------------------------------------------------------- raspored

    /// Ponovo raspoređuje panele aktivnog taba (posle podele, zatvaranja,
    /// promene veličine prozora ili fonta) i prepisuje ih u Slint.
    pub(crate) fn layout_active(&mut self) {
        let area = self.area_rect();
        let gap = self.gap();
        let Some(tab) = self.tabs.get(self.active) else { return };

        let mut rects = Vec::new();
        let mut dividers = Vec::new();
        if tab.zoomed {
            rects.push((tab.focused, area));
        } else {
            tab.root.layout(area, gap, &mut rects, &mut dividers);
        }

        let sizes: Vec<_> = rects.iter().map(|(id, r)| (*id, *r, self.grid_for(*r))).collect();
        let tab = &mut self.tabs[self.active];
        for (id, rect, (size, cell)) in sizes {
            if let Some(p) = tab.pane_mut(id) {
                p.rect = rect;
                p.session.resize(size, cell);
            }
        }

        // Slint modeli: prazni redovi se popune u redraw_pane
        self.pane_rows = rects.iter().map(|(id, _)| *id).collect();
        let tab = &self.tabs[self.active];
        let views: Vec<PaneView> = rects
            .iter()
            .filter_map(|(id, r)| {
                let p = tab.pane(*id)?;
                Some(PaneView {
                    id: *id as i32,
                    x: r.x,
                    y: r.y,
                    width: r.w,
                    height: r.h,
                    runs: ModelRc::from(p.runs.clone()),
                    focused: *id == tab.focused,
                    ..Default::default()
                })
            })
            .collect();
        update_model(&self.pane_model, views);
        update_model(
            &self.divider_model,
            dividers
                .iter()
                .map(|d| Divider {
                    id: d.split_id as i32,
                    x: d.rect.x,
                    y: d.rect.y,
                    width: d.rect.w,
                    height: d.rect.h,
                    vertical: d.dir == Dir::Row,
                })
                .collect(),
        );
        self.dividers = dividers;
        self.place_search();
        self.redraw();
    }

    /// Traka za pretragu stoji u gornjem desnom uglu panela u kome se traži
    fn place_search(&self) {
        let pane = self.search.borrow().as_ref().map(|s| s.pane);
        if let Some(r) = pane.and_then(|id| self.active_tab()?.pane(id)).map(|p| p.rect) {
            self.window.set_search_pane_x(r.x);
            self.window.set_search_pane_y(r.y);
            self.window.set_search_pane_width(r.w);
        }
    }

    /// Promena veličine prozora ili fonta
    pub fn resize_all(&mut self) {
        self.layout_active();
    }

    /// Prevlačenje razdelnika mišem (x, y u površini za terminale)
    pub fn drag_divider(&mut self, split_id: u64, x: f32, y: f32) {
        let Some(d) = self.dividers.iter().find(|d| d.split_id == split_id).copied() else { return };
        let ratio = match d.dir {
            Dir::Row => (x - d.parent.x) / d.parent.w.max(1.0),
            Dir::Column => (y - d.parent.y) / d.parent.h.max(1.0),
        };
        if let Some(tab) = self.tabs.get_mut(self.active)
            && tab.root.set_ratio(split_id, ratio)
        {
            self.layout_active();
        }
    }

    // ---------------------------------------------------------------- paneli

    fn spawn_pane(&mut self, rect: Rect, cwd: Option<PathBuf>) -> Option<Pane> {
        let (size, cell) = self.grid_for(rect);
        let id = self.alloc_id();
        let shell = Some(self.config.terminal.shell.trim().to_string()).filter(|s| !s.is_empty());
        match Session::spawn(size, cell, cwd, shell, self.term_config(), event_sink(id)) {
            Ok(session) => {
                let mut pane = Pane {
                    id,
                    session,
                    auto_title: None,
                    cwd_title: String::new(),
                    runs: Rc::new(VecModel::default()),
                    rect,
                };
                pane.refresh_cwd_title();
                Some(pane)
            }
            Err(e) => {
                self.show_error(&format!("Ne mogu da pokrenem shell: {e}"));
                None
            }
        }
    }

    /// Deli aktivni panel; novi panel dobija isti folder i fokus.
    pub fn split_focused(&mut self, dir: Dir) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let Some(cur) = tab.focused_pane() else { return };
        let (cur_id, cur_rect) = (cur.id, cur.rect);
        let cwd = cur.session.cwd();
        // Približna veličina dok layout ne izračuna tačnu
        let half = match dir {
            Dir::Row => Rect { w: cur_rect.w / 2.0, ..cur_rect },
            Dir::Column => Rect { h: cur_rect.h / 2.0, ..cur_rect },
        };
        let Some(pane) = self.spawn_pane(half, cwd) else { return };
        let split_id = self.alloc_id();
        let new_id = pane.id;
        let tab = &mut self.tabs[self.active];
        tab.panes.push(pane);
        tab.root.split(cur_id, new_id, dir, split_id);
        tab.focused = new_id;
        tab.zoomed = false;
        self.after_focus_change();
        self.layout_active();
        self.sync_tabs();
    }

    pub fn focus_pane(&mut self, id: u64) {
        let Some(tab) = self.tabs.get_mut(self.active) else { return };
        if tab.focused == id || tab.pane(id).is_none() {
            return;
        }
        tab.focused = id;
        if tab.zoomed {
            self.layout_active();
        } else {
            // Samo osveži oznaku fokusa na panelima
            for (row, pid) in self.pane_rows.iter().enumerate() {
                if let Some(mut v) = self.pane_model.row_data(row) {
                    v.focused = *pid == id;
                    self.pane_model.set_row_data(row, v);
                }
            }
            self.redraw_focused();
        }
        self.after_focus_change();
        self.sync_tabs();
    }

    /// Stanje miša pripada prethodnom panelu; pretraga ostaje u svom panelu
    fn after_focus_change(&mut self) {
        self.selecting = false;
        self.reported_button = None;
        self.last_reported_cell = None;
        self.scroll_acc = 0.0;
        self.wake_cursor();
    }

    /// Alt+strelica: fokus na susedni panel
    pub fn focus_dir(&mut self, side: layout::Side) {
        let rects: Vec<(u64, Rect)> = match self.active_tab() {
            Some(t) if !t.zoomed => t.panes.iter().map(|p| (p.id, p.rect)).collect(),
            _ => return,
        };
        if let Some(id) = layout::neighbor(&rects, self.focused_id(), side) {
            self.focus_pane(id);
        }
    }

    /// Alt+Shift+strelica: pomeri granicu aktivnog panela
    pub fn grow_focused(&mut self, side: layout::Side) {
        let focused = self.focused_id();
        if let Some(tab) = self.tabs.get_mut(self.active)
            && !tab.zoomed
            && tab.root.grow(focused, side, GROW_STEP)
        {
            self.layout_active();
        }
    }

    /// Ctrl+Shift+Z: aktivni panel preko celog taba i nazad
    pub fn toggle_zoom(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active)
            && tab.panes.len() > 1
        {
            tab.zoomed = !tab.zoomed;
            self.layout_active();
            self.sync_tabs();
        }
    }

    /// Ctrl+Shift+W: zatvori aktivni panel (poslednji panel zatvara tab)
    pub fn request_close_pane(&mut self) {
        let Some(pane) = self.active_tab().and_then(|t| t.focused_pane()) else { return };
        if self.config.window.confirm_close && pane.session.has_running_child() {
            let name = pane.label();
            self.ask_close(PendingClose::Pane(pane.id), &name);
        } else {
            let id = pane.id;
            self.remove_pane(id);
        }
    }

    /// Uklanja panel (shell se završio ili je zatvaranje potvrđeno)
    pub fn remove_pane(&mut self, id: u64) {
        let Some(ti) = self.tab_of_pane(id) else {
            return; // već uklonjen (Exit i ChildExit stižu oba)
        };
        let tab = &mut self.tabs[ti];
        // Fokus dobija panel iz iste podele (pre nego što se stablo promeni)
        let sibling = tab.root.sibling(id);
        let root = std::mem::replace(&mut tab.root, Node::Leaf(0));
        match root.remove(id) {
            None => {
                let tab_id = tab.id;
                self.remove_tab(tab_id);
                return;
            }
            Some(rest) => tab.root = rest,
        }
        tab.panes.retain(|p| p.id != id); // Drop gasi PTY
        if tab.focused == id {
            tab.focused = sibling.filter(|n| tab.root.contains(*n)).unwrap_or_else(|| tab.root.first_leaf());
        }
        tab.zoomed = false;

        if self.search.borrow().as_ref().is_some_and(|s| s.pane == id) {
            self.close_search();
        }
        if ti == self.active {
            self.after_focus_change();
            self.layout_active();
        }
        self.sync_tabs();
    }

    // ---------------------------------------------------------------- tabovi

    /// Otvara novi tab (u datom folderu) i prebacuje se na njega.
    pub fn new_tab(&mut self, cwd: Option<PathBuf>) {
        let area = self.area_rect();
        let Some(pane) = self.spawn_pane(area, cwd) else { return };
        let tab = Tab {
            id: self.alloc_id(),
            root: Node::Leaf(pane.id),
            focused: pane.id,
            panes: vec![pane],
            zoomed: false,
            custom_title: None,
            activity: false,
            bell: false,
        };
        // Novi tab ide odmah desno od aktivnog
        let pos = if self.tabs.is_empty() { 0 } else { self.active + 1 };
        self.tabs.insert(pos, tab);
        self.switch_to(pos);
    }

    /// Novi tab u folderu u kom je aktivni panel
    pub fn new_tab_here(&mut self) {
        let cwd = self.active_tab().and_then(|t| t.focused_pane()).and_then(|p| p.session.cwd());
        self.new_tab(cwd);
    }

    pub fn switch_to(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        if self.search.borrow().is_some() {
            self.close_search();
        }
        self.active = index;
        let tab = &mut self.tabs[index];
        tab.activity = false;
        tab.bell = false;
        self.after_focus_change();
        // Tab je možda napravljen dok je prozor imao drugu veličinu
        self.layout_active();
        self.sync_tabs();
        self.window.invoke_focus_terminal();
    }

    pub fn next_tab(&mut self, step: isize) {
        let n = self.tabs.len() as isize;
        if n > 1 {
            self.switch_to((self.active as isize + step).rem_euclid(n) as usize);
        }
    }

    /// Pomera aktivni tab levo/desno
    pub fn move_tab(&mut self, step: isize) {
        let n = self.tabs.len() as isize;
        let to = self.active as isize + step;
        if to < 0 || to >= n {
            return;
        }
        self.tabs.swap(self.active, to as usize);
        self.active = to as usize;
        self.sync_tabs();
    }

    /// Zatvaranje celog taba (× ili srednji klik): pita ako u nekom panelu radi program
    pub fn request_close_tab(&mut self, index: usize) {
        let Some(tab) = self.tabs.get(index) else { return };
        if self.config.window.confirm_close && tab.busy_panes() > 0 {
            let label = tab.label();
            self.ask_close(PendingClose::Tab(tab.id), &label);
        } else {
            let id = tab.id;
            self.remove_tab(id);
        }
    }

    pub fn remove_tab(&mut self, id: u64) {
        let Some(index) = self.tabs.iter().position(|t| t.id == id) else { return };
        if let Some(pane) = self.search.borrow().as_ref().map(|s| s.pane)
            && self.tabs[index].pane(pane).is_some()
        {
            *self.search.borrow_mut() = None;
            self.window.set_search_visible(false);
        }
        self.tabs.remove(index); // Drop gasi PTY-jeve
        if self.tabs.is_empty() {
            let _ = slint::quit_event_loop();
            return;
        }
        if index < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
        self.switch_to(self.active);
    }

    /// Zatvaranje prozora: pita ako bilo gde radi program
    pub fn request_close_window(&mut self) -> bool {
        if !self.config.window.confirm_close {
            return true;
        }
        let busy: Vec<String> = self.tabs.iter().filter(|t| t.busy_panes() > 0).map(|t| t.label()).collect();
        if busy.is_empty() {
            return true;
        }
        self.ask_close(PendingClose::Window, &busy.join(", "));
        false
    }

    fn ask_close(&mut self, what: PendingClose, names: &str) {
        self.pending_close = Some(what);
        let msg = match what {
            PendingClose::Pane(_) => format!("U panelu „{names}“ još radi program."),
            PendingClose::Tab(_) => format!("U tabu „{names}“ još radi program."),
            PendingClose::Window => format!("Programi još rade u: {names}."),
        };
        self.window.set_confirm_text(msg.into());
        self.window.set_confirm_visible(true);
    }

    pub fn confirm_close(&mut self, yes: bool) {
        self.window.set_confirm_visible(false);
        let pending = self.pending_close.take();
        if yes {
            match pending {
                Some(PendingClose::Pane(id)) => self.remove_pane(id),
                Some(PendingClose::Tab(id)) => self.remove_tab(id),
                Some(PendingClose::Window) => {
                    let _ = slint::quit_event_loop();
                }
                None => {}
            }
        }
        self.window.invoke_focus_terminal();
    }

    pub fn rename_tab(&mut self, index: usize, name: &str) {
        if let Some(tab) = self.tabs.get_mut(index) {
            let name = name.trim();
            // Prazno ime vraća automatski naslov
            tab.custom_title = (!name.is_empty()).then(|| name.to_string());
            self.sync_tabs();
        }
        self.window.invoke_focus_terminal();
    }

    pub fn set_auto_title(&mut self, pane: u64, title: String) {
        if let Some(ti) = self.tab_of_pane(pane)
            && let Some(p) = self.tabs[ti].pane_mut(pane)
        {
            p.auto_title = (!title.is_empty() && title != "rTerm").then_some(title);
            self.sync_tabs();
        }
    }

    /// Novi izlaz u nekom panelu
    pub fn on_output(&mut self, pane: u64) {
        let Some(ti) = self.tab_of_pane(pane) else { return };
        if ti == self.active {
            self.redraw_pane(pane);
            if pane == self.focused_id() {
                self.wake_cursor();
            }
        } else if !self.tabs[ti].activity {
            self.tabs[ti].activity = true;
            self.sync_tabs();
        }
    }

    pub fn on_bell(&mut self, pane: u64) {
        if let Some(ti) = self.tab_of_pane(pane)
            && ti != self.active
        {
            self.tabs[ti].bell = true;
            self.sync_tabs();
        }
    }

    /// Periodično: osveži naslove po folderu (za shell-ove koji ne šalju naslov)
    pub fn tick(&mut self) {
        self.reload_if_changed();
        let mut changed = false;
        for tab in &mut self.tabs {
            for p in &mut tab.panes {
                changed |= p.refresh_cwd_title();
            }
        }
        if changed {
            self.sync_tabs();
        }
    }

    /// Prepisuje stanje tabova u Slint model i naslov prozora
    pub(crate) fn sync_tabs(&self) {
        let show = self.config.window.tab_bar == TabBarMode::Always || self.tabs.len() > 1;
        self.window.set_tabbar_visible(show);
        let infos: Vec<TabInfo> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(i, t)| TabInfo {
                title: t.label().into(),
                active: i == self.active,
                activity: t.activity,
                bell: t.bell,
            })
            .collect();
        // Menjamo samo izmenjene redove: set_vec bi iznova napravio sve dugmiće
        // tabova, pa bi se npr. izgubio dupli klik (preimenovanje).
        if self.tab_model.row_count() == infos.len() {
            for (i, info) in infos.into_iter().enumerate() {
                if self.tab_model.row_data(i).as_ref() != Some(&info) {
                    self.tab_model.set_row_data(i, info);
                }
            }
        } else {
            self.tab_model.set_vec(infos);
        }
        self.window.set_active_tab(self.active as i32);
        if let Some(tab) = self.active_tab() {
            self.window.set_window_title(format!("{} — rTerm", tab.label()).into());
        }
    }

    /// Boje razdelnika i zatamnjenja neaktivnih panela prate temu
    pub(crate) fn apply_pane_colors(&self) {
        let ui = self.theme.ui();
        self.window.set_divider_color(to_slint(mix(self.theme.background, ui.text, 0.18)));
        let dim = if self.theme.is_dark() { 0.28 } else { 0.18 };
        let base = if self.theme.is_dark() { alacritty_terminal::vte::ansi::Rgb { r: 0, g: 0, b: 0 } } else { self.theme.background };
        let c = to_slint(base);
        self.window.set_dim_color(slint::Color::from_argb_u8((dim * 255.0) as u8, c.red(), c.green(), c.blue()));
    }

    // ---------------------------------------------------------------- dropdown

    /// Prečica (rterm --dropdown) je pritisnuta ponovo: sakrij ili pokaži
    pub fn toggle_dropdown(&mut self) {
        if self.dropdown_visible {
            self.hide_dropdown();
        } else {
            self.show_dropdown();
        }
    }

    pub fn show_dropdown(&mut self) {
        let _ = self.window.show();
        self.dropdown_visible = true;
        self.place_dropdown();
        // Pri prvom pokretanju winit prozor nastaje tek kad krene event loop —
        // zato još jednom, odmah posle toga.
        slint::Timer::single_shot(Duration::from_millis(30), || with_app(|app| app.place_dropdown()));
        self.window.invoke_focus_terminal();
    }

    pub fn hide_dropdown(&mut self) {
        let _ = self.window.hide();
        self.dropdown_visible = false;
    }

    /// Širina/visina u % monitora, gore na sredini.
    /// Na Waylandu položaj bira kompozitor (vidi labwc primer u README).
    pub(crate) fn place_dropdown(&self) {
        use slint::winit_030::WinitWindowAccessor;
        if !self.dropdown {
            return;
        }
        let cfg = &self.config.dropdown;
        let monitor = self
            .window
            .window()
            .with_winit_window(|w| {
                let m = w.current_monitor().or_else(|| w.primary_monitor())?;
                let scale = m.scale_factor() as f32;
                let size = m.size();
                let pos = m.position();
                Some((
                    pos.x as f32 / scale,
                    pos.y as f32 / scale,
                    size.width as f32 / scale,
                    size.height as f32 / scale,
                ))
            })
            .flatten();
        let Some((mx, my, mw, mh)) = monitor else { return };
        let w = (mw * cfg.width.clamp(20, 100) as f32 / 100.0).round();
        let h = (mh * cfg.height.clamp(10, 100) as f32 / 100.0).round();
        let win = self.window.window();
        win.set_size(slint::LogicalSize::new(w, h));
        win.set_position(slint::LogicalPosition::new(mx + (mw - w) / 2.0, my));
    }

    // ---------------------------------------------------------------- pretraga

    pub fn open_search(&mut self) {
        let pane = self.focused_id();
        let mut search = self.search.borrow_mut();
        match search.as_mut() {
            // Već otvorena: prebaci na aktivni panel
            Some(s) => s.pane = pane,
            None => *search = Some(Search::new(pane)),
        }
        drop(search);
        self.place_search();
        self.window.set_search_visible(true);
        self.window.invoke_focus_search();
        self.search_changed(None);
    }

    /// Promena teksta ili opcija; `None` = ponovi sa trenutnim tekstom
    pub fn search_changed(&mut self, text: Option<&str>) {
        let pane_id = {
            let mut search = self.search.borrow_mut();
            let Some(s) = search.as_mut() else { return };
            if let Some(t) = text {
                s.query = t.to_string();
            }
            s.case_sensitive = self.window.get_search_case();
            s.regex_mode = self.window.get_search_regex();
            s.compile();
            if let Some(p) = self.find_pane(s.pane) {
                let mut term = p.session.term.lock();
                if s.active() {
                    s.jump_first(&mut term);
                } else {
                    term.scroll_display(Scroll::Bottom);
                }
            }
            self.window.set_search_counter(s.counter().into());
            self.window.set_search_error(s.error);
            s.pane
        };
        self.redraw_pane(pane_id);
    }

    pub fn search_step(&mut self, up: bool) {
        let pane_id = {
            let mut search = self.search.borrow_mut();
            let Some(s) = search.as_mut() else { return };
            if let Some(p) = self.find_pane(s.pane) {
                s.step(&mut p.session.term.lock(), up);
            }
            self.window.set_search_counter(s.counter().into());
            s.pane
        };
        self.redraw_pane(pane_id);
    }

    pub fn close_search(&mut self) {
        let pane = self.search.borrow_mut().take().map(|s| s.pane);
        self.window.set_search_visible(false);
        if let Some(id) = pane {
            self.redraw_pane(id);
        }
        self.window.invoke_focus_terminal();
    }

    // ---------------------------------------------------------------- tastatura

    pub fn on_key(&mut self, text: &str, ctrl: bool, alt: bool, shift: bool) -> bool {
        // Kucanje skida podvlačenje linka (osim samog Ctrl-a)
        if !ctrl && let Some((p, _)) = self.hover_link.take() {
            self.redraw_pane(p);
        }
        if self.shortcut(text, ctrl, alt, shift) {
            return true;
        }
        let mode = self.mode();
        let Some(bytes) = input::key_to_bytes(text, ctrl, alt, mode) else {
            return false;
        };
        {
            // Kucanje vraća prikaz na dno i briše selekciju
            let mut term = self.session().term.lock();
            term.scroll_display(Scroll::Bottom);
            term.selection = None;
        }
        self.session().write(bytes);
        self.redraw_focused();
        self.wake_cursor();
        true
    }

    /// Prečice terminala. Vraća true ako je taster "potrošen".
    fn shortcut(&mut self, text: &str, ctrl: bool, alt: bool, shift: bool) -> bool {
        let is = |k: slint::platform::Key| text == SharedString::from(k).as_str();
        use slint::platform::Key;

        if ctrl && shift {
            match text.to_lowercase().as_str() {
                "c" => {
                    self.copy(Kind::Clipboard);
                    return true;
                }
                "v" => {
                    self.paste(Kind::Clipboard);
                    return true;
                }
                "t" => {
                    self.new_tab_here();
                    return true;
                }
                "w" => {
                    self.request_close_pane();
                    return true;
                }
                "e" => {
                    self.split_focused(Dir::Row);
                    return true;
                }
                "o" => {
                    self.split_focused(Dir::Column);
                    return true;
                }
                "z" => {
                    self.toggle_zoom();
                    return true;
                }
                "f" => {
                    self.open_search();
                    return true;
                }
                "r" => {
                    self.window.invoke_start_rename(self.active as i32);
                    return true;
                }
                "p" => {
                    self.open_settings();
                    return true;
                }
                _ => {}
            }
            // Ctrl+Shift+PgUp/PgDn: pomeri tab
            if is(Key::PageUp) {
                self.move_tab(-1);
                return true;
            }
            if is(Key::PageDown) {
                self.move_tab(1);
                return true;
            }
        }

        // Ctrl+= / Ctrl++ / Ctrl+- / Ctrl+0: privremena veličina fonta
        if ctrl && !alt {
            let step = match text {
                "=" | "+" => Some(1.0),
                "-" | "_" => Some(-1.0),
                "0" | ")" => Some(0.0),
                _ => None,
            };
            if let Some(step) = step {
                self.zoom = if step == 0.0 { 0.0 } else { self.zoom + step };
                self.apply_font();
                return true;
            }
        }

        if ctrl {
            // Ctrl+Tab / Ctrl+Shift+Tab, Ctrl+PgDn / Ctrl+PgUp: sledeći / prethodni tab
            if is(Key::Tab) {
                self.next_tab(if shift { -1 } else { 1 });
                return true;
            }
            if is(Key::Backtab) {
                self.next_tab(-1);
                return true;
            }
            if !shift && is(Key::PageDown) {
                self.next_tab(1);
                return true;
            }
            if !shift && is(Key::PageUp) {
                self.next_tab(-1);
                return true;
            }
        }

        // Alt+strelica: fokus na susedni panel; Alt+Shift+strelica: menja veličinu
        if alt && !ctrl {
            let side = if is(Key::LeftArrow) {
                Some(layout::Side::Left)
            } else if is(Key::RightArrow) {
                Some(layout::Side::Right)
            } else if is(Key::UpArrow) {
                Some(layout::Side::Up)
            } else if is(Key::DownArrow) {
                Some(layout::Side::Down)
            } else {
                None
            };
            // Sa jednim panelom Alt+strelica ide programu (npr. reč levo/desno)
            let multi = self.active_tab().is_some_and(|t| t.panes.len() > 1);
            if let Some(side) = side
                && multi
            {
                if shift {
                    self.grow_focused(side);
                } else {
                    self.focus_dir(side);
                }
                return true;
            }
        }

        // Alt+1..9: skok na tab (Alt+9 = poslednji)
        if alt && !ctrl && !shift
            && let Some(d) = text.chars().next().and_then(|c| c.to_digit(10))
            && text.chars().count() == 1
            && d >= 1
        {
            let index = if d == 9 { self.tabs.len() - 1 } else { d as usize - 1 };
            if index < self.tabs.len() {
                self.switch_to(index);
                return true;
            }
        }

        if shift && !ctrl {
            let scroll = if is(Key::PageUp) {
                Some(Scroll::PageUp)
            } else if is(Key::PageDown) {
                Some(Scroll::PageDown)
            } else if is(Key::Home) {
                Some(Scroll::Top)
            } else if is(Key::End) {
                Some(Scroll::Bottom)
            } else {
                None
            };
            // U alternativnom ekranu (vim, less) nema istorije — taster ide programu
            if let Some(s) = scroll
                && !self.mode().contains(TermMode::ALT_SCREEN)
            {
                self.session().term.lock().scroll_display(s);
                self.redraw_focused();
                return true;
            }
        }
        false
    }

    // ---------------------------------------------------------------- clipboard

    fn copy(&mut self, kind: Kind) {
        let text = self.session().term.lock().selection_to_string();
        if let Some(text) = text {
            self.clipboard.set(kind, text);
        }
    }

    fn paste(&mut self, kind: Kind) {
        if let Some(text) = self.clipboard.get(kind) {
            self.paste_text(&text);
        }
    }

    pub fn paste_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let bracketed = self.mode().contains(TermMode::BRACKETED_PASTE);
        let bytes = if bracketed {
            // ESC iz teksta bi mogao da "pobegne" iz bracketed paste režima
            let clean = text.replace('\x1b', "");
            format!("\x1b[200~{clean}\x1b[201~").into_bytes()
        } else {
            // Bez bracketed paste-a shell očekuje \r umesto \n
            text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
        };
        self.session().term.lock().scroll_display(Scroll::Bottom);
        self.session().write(bytes);
        self.redraw_focused();
    }

    // ---------------------------------------------------------------- miš

    /// Pretvara piksele u ćeliju na ekranu (kolona, red) i stranu ćelije.
    fn cell_at(&self, x: f32, y: f32) -> (usize, usize, Side) {
        let (cw, ch) = self.cell();
        let term = self.session().term.lock();
        let max_col = term.columns().saturating_sub(1);
        let max_line = term.screen_lines().saturating_sub(1);
        let col = ((x / cw).floor().max(0.0) as usize).min(max_col);
        let line = ((y / ch).floor().max(0.0) as usize).min(max_line);
        let side = if x - col as f32 * cw < cw / 2.0 { Side::Left } else { Side::Right };
        (col, line, side)
    }

    /// Ćelija na ekranu → tačka u mreži (uzima u obzir skrolovanje u istoriju)
    fn grid_point(&self, col: usize, line: usize) -> Point {
        let offset = self.session().term.lock().grid().display_offset() as i32;
        Point::new(Line(line as i32 - offset), Column(col))
    }

    pub fn on_pointer(&mut self, pane: u64, kind: i32, button: i32, x: f32, y: f32, mods: Mods) {
        // Klik u drugi panel ga fokusira; pomeranje miša iznad neaktivnog panela ignorišemo
        // (dok je dugme pritisnuto, Slint šalje događaje panelu u kome je počelo).
        if kind == 0 {
            self.focus_pane(pane);
        }
        if pane != self.focused_id() {
            return;
        }
        let (col, line, side) = self.cell_at(x, y);
        let mode = self.mode();
        self.hover_cell = (col, line);

        // Ctrl + miš: linkovi (rade i kad program prima miš)
        if !self.selecting && self.handle_link(pane, kind, button, col, line, mods) {
            return;
        }

        // Program traži miš (htop, mc...) — osim ako se drži Shift
        let reporting = mode.intersects(TermMode::MOUSE_MODE) && !mods.shift;
        if reporting && !self.selecting {
            self.report_pointer(kind, button, col, line, mods, mode);
            return;
        }

        match (kind, button) {
            // Levi klik: počni selekciju (1x = znak, 2x = reč, 3x = linija)
            (0, 0) => {
                let point = self.grid_point(col, line);
                let now = Instant::now();
                self.click_count = match self.last_click {
                    Some((t, p)) if now - t < MULTI_CLICK && p == point => self.click_count % 3 + 1,
                    _ => 1,
                };
                self.last_click = Some((now, point));

                let ty = match self.click_count {
                    2 => SelectionType::Semantic,
                    3 => SelectionType::Lines,
                    _ => SelectionType::Simple,
                };
                self.session().term.lock().selection = Some(Selection::new(ty, point, side));
                self.selecting = true;
                if self.click_count > 1 {
                    self.copy(Kind::Primary);
                }
                self.redraw_focused();
            }
            // Pomeranje sa pritisnutim levim: proširi selekciju
            (2, _) if self.selecting => {
                let (_, ch) = self.cell();
                let area_h = self.focused_rect().h;
                // Vučenje iznad/ispod prozora skroluje istoriju
                if y < 0.0 {
                    self.session().term.lock().scroll_display(Scroll::Delta(1));
                } else if y > area_h + ch / 2.0 {
                    self.session().term.lock().scroll_display(Scroll::Delta(-1));
                }
                let point = self.grid_point(col, line);
                if let Some(sel) = self.session().term.lock().selection.as_mut() {
                    sel.update(point, side);
                }
                self.redraw_focused();
            }
            // Pusti levi: označeno ide u primary selekciju
            (1, 0) if self.selecting => {
                self.selecting = false;
                self.copy(Kind::Primary);
            }
            // Srednji klik: nalepi primary selekciju
            (0, 1) => self.paste(Kind::Primary),
            // Desni klik: kao Windows Terminal (vidi mouse.right_click u configu)
            (0, 2) => self.right_click(),
            _ => {}
        }
    }

    /// Desni klik: "copy-paste" kopira označeno (i skida oznaku), a bez oznake nalepi;
    /// "paste" uvek nalepi; "none" ne radi ništa.
    fn right_click(&mut self) {
        match self.config.mouse.right_click {
            RightClick::None => {}
            RightClick::Paste => self.paste(Kind::Clipboard),
            RightClick::CopyPaste => {
                let selected = self.session().term.lock().selection_to_string().filter(|t| !t.is_empty());
                match selected {
                    Some(text) => {
                        self.clipboard.set(Kind::Clipboard, text);
                        self.session().term.lock().selection = None;
                        self.redraw_focused();
                    }
                    None => self.paste(Kind::Clipboard),
                }
            }
        }
    }

    /// Ctrl+pomeranje podvlači link, Ctrl+levi klik ga otvara. Vraća true ako je klik potrošen.
    fn handle_link(&mut self, pane: u64, kind: i32, button: i32, col: usize, line: usize, mods: Mods) -> bool {
        let link = if mods.ctrl {
            let point = self.grid_point(col, line);
            // Polja posebno: term se pozajmljuje iz tabs, a links menja svoj regex keš
            let Self { tabs, active, links, .. } = self;
            let tab = &tabs[*active];
            let term = tab.focused_pane().expect("aktivni panel postoji").session.term.lock();
            links.at(&term, point)
        } else {
            None
        };

        let new_hover = link.clone().map(|l| (pane, l));
        if new_hover != self.hover_link {
            let old = self.hover_link.take().map(|(p, _)| p);
            self.hover_link = new_hover;
            if let Some(p) = old.filter(|p| *p != pane) {
                self.redraw_pane(p);
            }
            self.redraw_pane(pane);
        }

        if kind == 0 && button == 0
            && let Some(link) = link
        {
            if let Err(e) = links::open(&link.uri) {
                self.show_error(&e);
            }
            return true;
        }
        false
    }

    fn report_pointer(&mut self, kind: i32, button: i32, col: usize, line: usize, mods: Mods, mode: TermMode) {
        let btn = match button {
            0 => Some(Button::Left),
            1 => Some(Button::Middle),
            2 => Some(Button::Right),
            _ => None,
        };
        let (action, btn) = match kind {
            0 => {
                self.reported_button = btn;
                (Action::Press, btn)
            }
            1 => (Action::Release, btn.or(self.reported_button.take())),
            _ => {
                // Ista ćelija — ništa novo za javiti
                if self.last_reported_cell == Some((col, line)) {
                    return;
                }
                (Action::Motion, self.reported_button)
            }
        };
        self.last_reported_cell = Some((col, line));
        if btn.is_none() && action != Action::Motion {
            return;
        }
        if let Some(bytes) = mouse::report(mode, btn, action, col, line, mods) {
            self.session().write(bytes);
        }
    }

    /// Scrollbar: postavi prikaz tako da je `offset` linija skrolovano od dna.
    pub fn scroll_to(&mut self, pane: u64, offset: i32) {
        let Some(p) = self.active_tab().and_then(|t| t.pane(pane)) else { return };
        {
            let mut term = p.session.term.lock();
            let current = term.grid().display_offset() as i32;
            let target = offset.clamp(0, term.grid().history_size() as i32);
            if target == current {
                return;
            }
            term.scroll_display(Scroll::Delta(target - current));
        }
        self.redraw_pane(pane);
    }

    /// Točkić / touchpad. `dy` je u pikselima (Slint: 60px po kliku točkića), pozitivno = gore.
    pub fn on_scroll(&mut self, pane: u64, dy: f32, mods: Mods) -> bool {
        // Točkić iznad neaktivnog panela ga prvo fokusira
        self.focus_pane(pane);
        let mode = self.mode();
        let to_program = !mods.shift
            && (mode.intersects(TermMode::MOUSE_MODE)
                || mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL));

        // Programu jedan događaj po kliku; istorija 3 linije po kliku
        let unit = if to_program { WHEEL_NOTCH } else { WHEEL_NOTCH / 3.0 };
        self.scroll_acc += dy;
        let lines = (self.scroll_acc / unit).trunc() as i32;
        if lines == 0 {
            return true;
        }
        self.scroll_acc -= lines as f32 * unit;

        if mode.intersects(TermMode::MOUSE_MODE) && !mods.shift {
            // Program prima točkić kao dugmad 64/65
            let (col, line) = self.hover_cell;
            let btn = if lines > 0 { Button::WheelUp } else { Button::WheelDown };
            for _ in 0..lines.unsigned_abs().min(10) {
                if let Some(b) = mouse::report(mode, Some(btn), Action::Press, col, line, mods) {
                    self.session().write(b);
                }
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) && !mods.shift {
            // less, man, vim bez miša: točkić šalje 3 strelice po kliku
            let app = mode.contains(TermMode::APP_CURSOR);
            let key = match (lines > 0, app) {
                (true, true) => "\x1bOA",
                (true, false) => "\x1b[A",
                (false, true) => "\x1bOB",
                (false, false) => "\x1b[B",
            };
            self.session().write(key.repeat(lines.unsigned_abs() as usize * 3).into_bytes());
        } else {
            // Shift = brže skrolovanje
            let lines = if mods.shift { lines * 4 } else { lines };
            self.session().term.lock().scroll_display(Scroll::Delta(lines));
            self.redraw_focused();
        }
        true
    }
}
