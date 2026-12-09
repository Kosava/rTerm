//! rTerm — terminal emulator (Rust + Slint).

mod app;
mod clipboard;
mod config;
mod dropdown;
mod fonts;
mod input;
mod layout;
mod links;
mod mouse;
mod prefs;
mod render;
mod search;
mod terminal;
mod theme;
mod themes;

use std::rc::Rc;
use std::time::Duration;

use slint::{CloseRequestResponse, ComponentHandle, ModelRc, VecModel};

use app::{with_app, App};
use mouse::Mods;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("rterm {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "rterm {} — terminal emulator\n\n\
             Upotreba:\n  \
             rterm              običan prozor\n  \
             rterm --dropdown   dropdown terminal (kao Yakuake); ponovni poziv ga sakriva/prikazuje\n  \
             rterm --version",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    let dropdown = args.iter().any(|a| a == "--dropdown");

    // Dropdown već radi: samo mu javi da se sakrije/pokaže
    if dropdown && dropdown::send_toggle() {
        return Ok(());
    }

    // app_id na Waylandu (WM_CLASS na X11) — po njemu labwc prepoznaje prozor
    let _ = slint::set_xdg_app_id(if dropdown { "rterm-dropdown" } else { "rterm" });

    let window = MainWindow::new()?;
    window.set_dropdown(dropdown);

    let tabs = Rc::new(VecModel::<TabInfo>::default());
    window.set_tabs(ModelRc::from(tabs.clone()));

    // --- terminal
    window.on_key_pressed(|text, ctrl, alt, shift| with_app(|app| app.on_key(&text, ctrl, alt, shift)));
    window.on_pointer(|pane, kind, button, x, y, shift, alt, ctrl| {
        with_app(|app| app.on_pointer(pane as u64, kind, button, x, y, Mods { shift, alt, ctrl }));
    });
    window.on_scrolled(|pane, dy, shift, alt, ctrl| {
        with_app(|app| app.on_scroll(pane as u64, dy, Mods { shift, alt, ctrl }))
    });
    window.on_scroll_to(|pane, offset| with_app(|app| app.scroll_to(pane as u64, offset)));
    window.on_divider_dragged(|id, x, y| with_app(|app| app.drag_divider(id as u64, x, y)));

    // --- pretraga
    window.on_search_changed(|text| with_app(|app| app.search_changed(Some(&text))));
    window.on_search_step(|up| with_app(|app| app.search_step(up)));
    window.on_search_closed(|| with_app(|app| app.close_search()));
    window.on_area_resized(|| with_app(|app| app.resize_all()));

    // --- tabovi
    window.on_new_tab(|| with_app(|app| app.new_tab_here()));
    // Klik na već aktivan tab ne radi ništa — inače bi dupli klik (preimenovanje)
    // odmah izgubio fokus u korist terminala.
    window.on_tab_clicked(|i| {
        with_app(|app| {
            if i as usize != app.active {
                app.switch_to(i as usize)
            }
        })
    });
    window.on_tab_close(|i| with_app(|app| app.request_close_tab(i as usize)));
    window.on_tab_renamed(|i, name| with_app(|app| app.rename_tab(i as usize, &name)));
    window.on_confirm_close(|yes| with_app(|app| app.confirm_close(yes)));
    window.on_open_settings(|| with_app(|app| app.open_settings()));

    // Zatvaranje prozora (X, Alt+F4): pitaj ako nešto radi.
    // Dropdown se samo sakrije — sesije ostaju žive.
    window.window().on_close_requested(move || {
        if dropdown {
            with_app(|app| app.hide_dropdown());
            return CloseRequestResponse::KeepWindowShown;
        }
        if with_app(|app| app.request_close_window()) {
            CloseRequestResponse::HideWindow
        } else {
            CloseRequestResponse::KeepWindowShown
        }
    });

    app::install(App::new(window.clone_strong(), tabs));
    with_app(|app| {
        app.dropdown = dropdown;
        app.load_initial_config();
        app.new_tab(None);
    });

    // Jednom u sekundi osveži naslove tabova po folderu shell-a
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), || with_app(|app| app.tick()));

    if dropdown {
        // Poruke sa socket-a stižu u pozadinskom thread-u -> na UI thread
        if let Err(e) = dropdown::listen(|| {
            let _ = slint::invoke_from_event_loop(|| with_app(|app| app.toggle_dropdown()));
        }) {
            eprintln!("rterm: dropdown socket nije dostupan ({e}); prečica neće moći da ga sakrije");
        }
        with_app(|app| app.show_dropdown());
        // Sakriven prozor ne gasi program — radi dok se ne zatvori poslednji tab
        slint::run_event_loop_until_quit()?;
        dropdown::cleanup();
    } else {
        window.run()?;
    }
    Ok(())
}
