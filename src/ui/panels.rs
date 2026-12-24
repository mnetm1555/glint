use super::{Panel, app, file_url, skin_for, widgets::*};
use crate::{access, core::{auth, boost, config::{self, Account, Instance, Kind, Loader}, install}, jobs::{self, Login}};
use objc2::rc::Retained;
use objc2_app_kit::*;
use objc2_foundation::*;

/// A panel on screen, along with the handlers its controls point at.
pub struct Open {
    pub kind: Panel,
    pub view: Retained<NSVisualEffectView>,
    pub _handlers: Vec<Retained<Handler>>,
}

fn white(a: f64) -> Retained<NSColor> { rgba(1., 1., 1., a) }

pub fn build(kind: Panel) -> Open {
    match kind { Panel::Instances => instances(), Panel::Accounts => accounts(), Panel::Settings => settings(), Panel::Access => access_panel(), Panel::Mods => super::mods::build(), Panel::New => super::create::build() }
}

// ---- Instances

fn instances() -> Open {
    let w = 336.;
    app().settle();
    let cfg = app().cfg.borrow().clone();
    // Six rows fit above the dock; the rest scroll.
    let shown = (cfg.instances.len() as f64 * 56.).min(336.).max(56.);
    let (view, c) = frosted(rect(0., 0., w, shown + 74.), 20.);
    let doc = flipped(rect(0., 0., w - 24., (cfg.instances.len() as f64 * 56.).max(shown)));
    if cfg.instances.is_empty() {
        paragraph(&doc, rect(12., 18., w - 48., 20.), "Loading versions", 13., &white(0.75));
    }
    for (n, i) in cfg.instances.iter().enumerate() {
        let row = flipped(rect(0., n as f64 * 56., w - 24., 56.));
        label(&row, rect(14., 9., 176., 20.), &i.name, &font(15., semibold()), &white(1.));
        let note = if i.loader == Loader::None { i.version.clone() } else { format!("{}, {}", i.version, i.loader.name()) };
        label(&row, rect(14., 30., 176., 16.), &note, &font(12., regular()), &white(0.62));
        if n == cfg.current { icon(&row, rect(200., 16., 24., 24.), "checkmark", 14., &amber()); }
        let it = i.clone();
        press(&row, &format!("Select {}", i.name), move || {
            app().cfg.borrow_mut().current = n;
            jobs::warm_up(it.clone());
            app().changed();
            app().show(None);
        });
        let x = flipped(rect(w - 24. - 40., 10., 36., 36.));
        icon(&x, rect(0., 0., 36., 36.), "trash", 13., &white(0.55));
        let dots = flipped(rect(w - 24. - 78., 10., 36., 36.));
        icon(&dots, rect(0., 0., 36., 36.), "ellipsis", 14., &white(0.75));
        let (it, anchor) = (i.clone(), dots.clone());
        press(&dots, &format!("More for {}", i.name), move || {
            // New per-instance features go in this list.
            let import = it.clone();
            app().menu(&anchor, vec![("Import Mods", "square.and.arrow.down", Box::new(move || super::mods::import(&import)))]);
        });
        row.addSubview(&dots);
        let gone = i.clone();
        press(&x, &format!("Delete {}", i.name), move || confirm_delete(&gone));
        row.addSubview(&x);
        doc.addSubview(&row);
        if n > 0 { hairline(&doc, 14., n as f64 * 56., w - 38.); }
    }
    let holder = card(&c, rect(12., 12., w - 24., shown));
    let scroll = scroller(rect(0., 0., w - 24., shown), &doc);
    holder.addSubview(&scroll);
    doc.scrollPoint(NSPoint::new(0., (cfg.current as f64 * 56. - 140.).max(0.)));
    chip(&c, rect(12., shown + 24., w - 24., 38.), "Other Instance", true, || app().show(Some(Panel::New)));
    Open { kind: Panel::Instances, view, _handlers: vec![] }
}

fn confirm_delete(i: &Instance) {
    if app().shared.lock().unwrap().status.busy() { return app().fail("Close Minecraft before deleting an instance"); }
    if jobs::is_boosting(&app().shared, i) { return app().notice("Adding speed mods", "Wait a few seconds, then delete it."); }
    let gone = i.clone();
    app().alert(&format!("Delete {}?", i.name), "Its worlds and mods move to the Trash.", "Delete", move || {
        let dir = gone.dir();
        if dir.exists() && let Err(e) = NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&file_url(&dir), None) {
            return app().fail(&e.localizedDescription().to_string());
        }
        crate::core::mods::forget(&gone);
        app().cfg.borrow_mut().remove_instance(&gone.id);
        app().changed();
    });
}

// ---- Accounts

fn accounts() -> Open {
    let w = 300.;
    let cfg = app().cfg.borrow().clone();
    let login = app().shared.lock().unwrap().login.clone();
    let (view, c) = frosted(rect(0., 0., w, 100.), 20.);
    let mut handlers = vec![];
    let mut y = 16.;

    if !cfg.accounts.is_empty() {
        let list = card(&c, rect(12., y - 4., w - 24., cfg.accounts.len() as f64 * 52.));
        for (i, a) in cfg.accounts.iter().enumerate() {
            let row = flipped(rect(0., i as f64 * 52., w - 24., 52.));
            avatar(&row, 12., 10., 32., &skin_for(Some(a)).face());
            label(&row, rect(54., 9., 150., 18.), &a.name, &font(14., semibold()), &white(1.));
            label(&row, rect(54., 28., 150., 15.), if a.kind == Kind::Microsoft { "Microsoft" } else { "Offline" }, &font(11.5, regular()), &white(0.62));
            if i == cfg.active { icon(&row, rect(206., 14., 24., 24.), "checkmark", 14., &amber()); }
            press(&row, &format!("Use {}", a.name), move || { app().cfg.borrow_mut().active = i; app().changed(); });
            let x = flipped(rect(236., 8., 36., 36.));
            icon(&x, rect(0., 0., 36., 36.), "minus.circle", 14., &white(0.6));
            let gone = a.clone();
            press(&x, &format!("Remove {}", a.name), move || confirm_remove(&gone));
            row.addSubview(&x);
            list.addSubview(&row);
            if i > 0 { hairline(&list, 54., i as f64 * 52., w - 78.); }
        }
        y += cfg.accounts.len() as f64 * 52. + 10.;
    }

    if let Login::Waiting(code) = &login {
        paragraph(&c, rect(20., y, w - 40., 34.), "The code is copied. Paste it on the page that opened in your browser, then sign in there.", 13., &white(0.85));
        let l = label(&c, rect(12., y + 42., w - 24., 40.), &code.user_code, &rounded(30., bold()), &white(1.));
        l.setAlignment(NSTextAlignment::Center);
        l.setSelectable(true);
        let (text, url) = (code.user_code.clone(), code.verification_uri.clone());
        chip(&c, rect(16., y + 94., w - 32., 36.), "Copy and Open Again", true, move || to_browser(&text, &url));
        chip(&c, rect(16., y + 138., w - 32., 32.), "Cancel", false, || jobs::cancel_sign_in(&app().shared));
        y += 170.;
    } else {
        let field = field(&c, rect(16., y, w - 32. - 72., 34.), "Offline player name", false);
        let note = paragraph(&c, rect(20., y + 38., w - 40., 34.), "Works in single-player and on servers that allow offline accounts.", 11.5, &white(0.62));
        let add = { let f = field.clone(); move || match Account::offline(&f.stringValue().to_string()) {
            Ok(a) => { app().cfg.borrow_mut().add(a); app().changed(); app().show(None); }
            Err(e) => { set_text(&note, &e); note.setTextColor(Some(&amber())); }
        }};
        let again = add.clone();
        handlers.push(on_change(&field, move |f| if !f.stringValue().is_empty() { again() }));
        chip(&c, rect(w - 16. - 64., y, 64., 34.), "Add", false, add);
        y += 84.;
        hairline(&c, 20., y, w - 40.);
        y += 14.;
        match auth::client_id(&cfg.client_id) {
            Some(id) => {
                let waiting = matches!(login, Login::Requesting);
                chip(&c, rect(16., y, w - 32., 36.), if waiting { "Contacting Microsoft" } else { "Sign In with Microsoft" }, true, move || if !waiting { jobs::sign_in(&app().shared, id.clone()) });
                y += 36.;
                if let Login::Failed(e) = &login {
                    paragraph(&c, rect(20., y + 8., w - 40., 50.), e, 12., &amber());
                    y += 58.;
                    if let Some((name, url)) = auth::help(e) { chip(&c, rect(16., y, w - 32., 34.), name, false, move || open_url(url)); y += 34.; }
                }
            }
            None => {
                paragraph(&c, rect(20., y, w - 40., 50.), auth::NEED_ID, 12., &white(0.75));
                chip(&c, rect(16., y + 56., w - 32., 34.), "Get a Client ID", false, || open_url(auth::GET_ID));
                chip(&c, rect(16., y + 98., w - 32., 34.), "Ask Mojang to Approve It", false, || open_url(auth::APPROVE_ID));
                let id = super::widgets::field(&c, rect(16., y + 140., w - 32., 34.), "Paste the client ID", false);
                let f = id.clone();
                // Only a whole ID counts, so the panel doesn't change while someone types.
                id.on_type(move || {
                    let s = f.stringValue().to_string();
                    if auth::looks_like_id(&s) { app().cfg.borrow_mut().client_id = s.trim().into(); app().save(); app().redraw(); }
                });
                y += 174.;
            }
        }
    }
    view.setFrame(rect(0., 0., w, y + 16.));
    Open { kind: Panel::Accounts, view, _handlers: handlers }
}

fn confirm_remove(a: &Account) {
    let gone = a.clone();
    app().alert(&format!("Remove {}?", a.name), "Worlds and settings stay on this Mac.", "Remove", move || {
        let i = app().cfg.borrow().accounts.iter().position(|b| *b == gone);
        if let Some(i) = i {
            app().cfg.borrow_mut().remove(i);
            if gone.kind == Kind::Microsoft { auth::sign_out(&gone.uuid); }
            app().changed();
        }
    });
}

// ---- Settings

/// Turning it on asks first, because it downloads mods.
fn toggle_boost(on: bool) {
    // The switch shows what is on disk, so it goes back until the mods are there.
    app().redraw();
    app().settle();
    let Some(i) = app().instance() else { return };
    if app().shared.lock().unwrap().status.busy() { return app().notice("Minecraft is busy", "Close the game first, then try again."); }
    if i.loader == Loader::None { return app().notice("No mod loader", &format!("{} can't run mods. Press the puzzle button to add Fabric first.", i.name)); }
    if on {
        if let Err(e) = boost::turn_off(&i) { app().notice("Couldn't turn it off", &e); }
        return;
    }
    app().ask_boost(i);
}

fn settings() -> Open {
    let (w, h) = (336., 476.);
    let (view, c) = frosted(rect(0., 0., w, h), 20.);
    let cfg = app().cfg.borrow().clone();
    let mut handlers = vec![];

    let memory = card(&c, rect(12., 12., w - 24., 78.));
    label(&memory, rect(14., 12., 150., 18.), "Memory", &font(14., medium()), &white(1.));
    let gb = |mb: u32| format!("{:.1} GB", mb as f64 / 1024.);
    let value = label(&memory, rect(w - 24. - 114., 12., 100., 18.), &gb(cfg.memory_mb), &font(14., regular()), &white(0.7));
    value.setAlignment(NSTextAlignment::Right);
    let slider = slider(rect(12., 38., w - 48., 28.));
    slider.setMinValue(1024.);
    // Leave macOS a quarter; past that the whole Mac starts swapping.
    slider.setMaxValue((config::system_memory_mb() / 4 * 3) as f64);
    slider.setDoubleValue(cfg.memory_mb as f64);
    slider.setAccessibilityLabel(Some(&NSString::from_str("Memory for Minecraft")));
    memory.addSubview(&slider);
    handlers.push(on_change(&slider, move |s| {
        let mb = (s.doubleValue() / 256.).round() as u32 * 256;
        app().cfg.borrow_mut().memory_mb = mb;
        set_text(&value, &gb(mb));
        app().save();
    }));

    let toggles = card(&c, rect(12., 100., w - 24., 138.));
    let toggle = |y: f64, title: &str, on: bool, set: fn(&mut config::Config, bool)| {
        label(&toggles, rect(14., y + 14., 210., 18.), title, &font(14., medium()), &white(1.));
        super::widgets::toggle(&toggles, w - 24. - 12. - 51., y + 7.5, title, on, move |on| {
            set(&mut app().cfg.borrow_mut(), on);
            app().save();
        });
    };
    toggle(0., "Hide while playing", cfg.hide_while_playing, |c, v| c.hide_while_playing = v);
    hairline(&toggles, 14., 46., w - 38.);
    toggle(46., "Install Java automatically", cfg.auto_java, |c, v| c.auto_java = v);
    hairline(&toggles, 14., 92., w - 38.);
    label(&toggles, rect(14., 106., 150., 18.), "Boost FPS", &font(14., medium()), &white(1.));
    if let Some(i) = app().instance() {
        if jobs::is_boosting(&app().shared, &i) {
            label(&toggles, rect(w - 24. - 114., 106., 100., 18.), "Adding", &font(14., regular()), &white(0.6)).setAlignment(NSTextAlignment::Right);
        } else {
            let on = boost::is_on(&i);
            super::widgets::toggle(&toggles, w - 24. - 12. - 51., 99.5, "Boost FPS", on, move |_| toggle_boost(on));
        }
    }

    let links = card(&c, rect(12., 248., w - 24., 144.));
    let link = |i: f64, title: &str, symbol: &str, go: fn()| {
        let row = flipped(rect(0., i * 36., w - 24., 36.));
        icon(&row, rect(10., 6., 24., 24.), symbol, 13., &white(0.8));
        label(&row, rect(42., 9., 220., 18.), title, &font(14., medium()), &white(1.));
        press(&row, title, go);
        links.addSubview(&row);
        if i > 0. { hairline(&links, 42., i * 36., w - 66.); }
    };
    link(0., "Accessibility", "accessibility", || app().show(Some(Panel::Access)));
    link(1., "Open mods folder", "puzzlepiece.extension", || if let Some(i) = app().instance() { open(i.mods()) });
    link(2., "Open game folder", "folder", || if let Some(i) = app().instance() { open(i.dir()) });
    link(3., "Repair and update this instance", "arrow.clockwise", || {
        if app().shared.lock().unwrap().status.busy() { return; }
        if let Some(i) = app().instance() {
            install::forget(&i);
            app().show(None);
            app().changed();
        }
    });

    label(&c, rect(26., 404., 200., 16.), "Microsoft client ID", &font(12., medium()), &white(0.7));
    let id = field(&c, rect(16., 426., w - 32., 34.), "Microsoft client ID", false);
    id.setStringValue(&NSString::from_str(&cfg.client_id));
    id.setPlaceholderString(Some(&NSString::from_str("Paste from Azure")));
    id.setFont(Some(&font(12., regular())));
    let f = id.clone();
    id.on_type(move || { app().cfg.borrow_mut().client_id = f.stringValue().to_string().trim().into(); app().save(); });
    Open { kind: Panel::Settings, view, _handlers: handlers }
}

fn access_panel() -> Open {
    let (w, h) = (336., 262.);
    let (view, c) = frosted(rect(0., 0., w, h), 20.);
    let cfg = app().cfg.borrow().clone();
    label(&c, rect(0., 16., w, 22.), "Accessibility", &font(16., semibold()), &white(1.)).setAlignment(NSTextAlignment::Center);
    let back = flipped(rect(12., 10., 70., 34.));
    label(&back, rect(6., 7., 60., 20.), "Back", &font(15., regular()), &amber());
    press(&back, "Back to Settings", || app().show(Some(Panel::Settings)));
    c.addSubview(&back);
    let rows = card(&c, rect(12., 52., w - 24., 198.));
    let row = |y: f64, title: &str, about: &str, on: bool, system: bool, set: fn(&mut config::Config, bool)| {
        label(&rows, rect(14., y + 14., 226., 18.), title, &font(14., medium()), &white(1.));
        paragraph(&rows, rect(14., y + 42., w - 52., 50.), if system { "On, because your Mac's settings ask for it." } else { about }, 12., &white(0.7));
        if system { label(&rows, rect(w - 24. - 114., y + 14., 100., 18.), "On", &font(14., regular()), &white(0.6)).setAlignment(NSTextAlignment::Right); return; }
        super::widgets::toggle(&rows, w - 24. - 12. - 51., y + 7.5, title, on, move |on| {
            { let mut c = app().cfg.borrow_mut(); set(&mut c, on); access::choose(c.calm, c.contrast); }
            app().save();
            restyle();
            app().redraw();
        });
    };
    row(0., "Reduce flashing and motion", access::CALM_NOTE, cfg.calm, access::system_calm() && !cfg.calm, |c, v| c.calm = v);
    hairline(&rows, 14., 110., w - 38.);
    row(112., "Higher contrast", access::CONTRAST_NOTE, cfg.contrast, access::system_contrast() && !cfg.contrast, |c, v| c.contrast = v);
    Open { kind: Panel::Access, view, _handlers: vec![] }
}

pub fn open_url(url: &str) {
    if url.starts_with("https://") && let Some(u) = NSURL::URLWithString(&NSString::from_str(url)) { NSWorkspace::sharedWorkspace().openURL(&u); }
}
/// Copies the sign-in code and opens the page that asks for it.
pub fn to_browser(code: &str, url: &str) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    board.setString_forType(&NSString::from_str(code), unsafe { NSPasteboardTypeString });
    open_url(url);
}

fn open(p: std::path::PathBuf) {
    let _ = std::fs::create_dir_all(&p);
    NSWorkspace::sharedWorkspace().openURL(&file_url(&p));
}
