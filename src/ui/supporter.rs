//! The window behind the heart: a box for the supporter code, then the looks it opens. Also choosing a skin.
use super::{AlertButton, Panel, app, panels::{Open, open_url}, widgets::*};
use crate::{core::{auth, config::{Account, Kind}, supporter::{self, Looks}}, jobs};
use objc2::{AnyThread, rc::Retained};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_quartz_core::kCAGravityResizeAspectFill;
use std::{cell::{Cell, RefCell}, path::PathBuf};

const W: f64 = 340.;
thread_local! {
    static TYPED: RefCell<String> = const { RefCell::new(String::new()) };
    static WRONG: Cell<bool> = const { Cell::new(false) };
}
fn white(a: f64) -> Retained<NSColor> { rgba(1., 1., 1., a) }
pub fn gold() -> Retained<NSColor> { rgba(1., 0.80, 0.26, 1.) }
pub fn paint(n: usize) -> Retained<NSColor> { let [r, g, b] = supporter::PAINTS[n].1.map(|v| v as f64 / 255.); rgba(r, g, b, 1.) }
/// Runs when the window closes.
pub fn closed() { TYPED.take(); WRONG.set(false); }

fn change(f: impl FnOnce(&mut Looks)) {
    let looks = { let mut c = app().cfg.borrow_mut(); c.looks = c.looks(); f(&mut c.looks); c.looks };
    // A skin that has gone missing can't be worn.
    if looks.own_skin && !supporter::own_skin().exists() { app().cfg.borrow_mut().looks.own_skin = false; }
    app().changed();
}
fn unlock() {
    let code = TYPED.with_borrow(|t| supporter::check(t));
    app().stop_typing();
    match code {
        Some(c) => { app().cfg.borrow_mut().supporter = c; closed(); app().changed(); }
        None => { WRONG.set(true); app().redraw(); }
    }
}
pub fn build() -> Open {
    let ours = app().cfg.borrow().is_supporter();
    let h = if ours { 360. } else { 318. };
    let (view, c) = frosted(rect(0., 0., W, h), 20.);
    fill(&c, &rgba(0.09, 0.09, 0.10, 0.45), 0.);
    label(&c, rect(0., 16., W, 22.), if ours { "Thank You for Your Support" } else { "Support Glint" }, &font(16., semibold()), &white(1.)).setAlignment(NSTextAlignment::Center);
    chip(&c, rect(24., h - 50., W - 48., 34.), "Done", false, || app().show(None));
    let mut o = Open { kind: Panel::Supporter, view, _handlers: vec![] };
    if ours { looks(&c); return o; }

    paragraph(&c, rect(24., 48., W - 48., 84.), supporter::ABOUT, 12.5, &white(0.8)).setAlignment(NSTextAlignment::Center);
    chip(&c, rect(24., 130., W - 48., 36.), "Buy a Coffee", true, || app().notice(jobs::DONATE.0, jobs::DONATE.1));
    let f = field(&c, rect(24., 178., W - 48. - 80., 34.), "Supporter code", false);
    f.setStringValue(&NSString::from_str(&TYPED.with_borrow(|t| t.clone())));
    let g = f.clone();
    f.on_type(move || TYPED.with_borrow_mut(|t| *t = g.stringValue().to_string()));
    o._handlers.push(on_change(&f, |f| if !f.stringValue().is_empty() { unlock() }));
    chip(&c, rect(W - 24. - 72., 178., 72., 34.), "Unlock", false, unlock);
    let (note, color) = if WRONG.get() { (supporter::WRONG, amber()) } else { (supporter::WHERE, white(0.7)) };
    paragraph(&c, rect(24., 222., W - 48., 34.), note, 12., &color).setAlignment(NSTextAlignment::Center);
    o
}
fn heading(c: &NSView, y: f64, text: &str) { label(c, rect(24., y, 180., 18.), text, &font(13., semibold()), &white(0.85)); }
fn looks(c: &NSView) {
    let looks = app().cfg.borrow().looks();
    heading(c, 48., "Background");
    for n in 0..supporter::CHOICES {
        let (x, y) = (24. + (n % 3) as f64 * 100., 72. + (n / 3) as f64 * 82.);
        let tile = flipped(rect(x, y, 92., 78.));
        if n == looks.scene { let ring = flipped(rect(0., 0., 92., 58.)); fill(&ring, &amber(), 11.); tile.addSubview(&ring); }
        let v = flipped(rect(3., 3., 86., 52.));
        fill(&v, &white(0.1), 9.);
        let data = NSData::with_bytes(supporter::SCENES[supporter::scene(n)].small);
        if let (Some(l), Some(i)) = (v.layer(), NSImage::initWithData(NSImage::alloc(), &data)) {
            unsafe { l.setContents(Some(&i)); l.setContentsGravity(kCAGravityResizeAspectFill); }
            l.setMasksToBounds(true);
        }
        tile.addSubview(&v);
        let name = supporter::choice_name(n);
        label(&tile, rect(0., 60., 92., 16.), name, &font(11.5, medium()), &white(if n == looks.scene { 1. } else { 0.75 })).setAlignment(NSTextAlignment::Center);
        let p = press(&tile, &format!("{name} background"), move || change(|l| l.scene = n));
        announce(&p, unsafe { NSAccessibilityRadioButtonRole }, n == looks.scene);
        c.addSubview(&tile);
    }
    heading(c, 242., "Play button");
    for (n, (name, _)) in supporter::PAINTS.iter().enumerate() {
        let dot = flipped(rect(24. + n as f64 * 51.6, 264., 34., 34.));
        if n == looks.paint { fill(&dot, &white(1.), 17.); }
        let v = flipped(rect(3., 3., 28., 28.));
        fill(&v, &paint(n), 14.);
        dot.addSubview(&v);
        let p = press(&dot, &format!("{name} Play button"), move || change(|l| l.paint = n));
        announce(&p, unsafe { NSAccessibilityRadioButtonRole }, n == looks.paint);
        c.addSubview(&dot);
    }
}
/// Customize Player, behind the ••• next to the account. It sits at the side, so the player stays in view.
pub fn player() -> Open {
    const W: f64 = 300.;
    let cfg = app().cfg.borrow().clone();
    let account = cfg.account().cloned();
    let microsoft = account.clone().filter(|a| a.kind == Kind::Microsoft);
    // Supporters get three rows where others get one button.
    let down = if cfg.is_supporter() { 48. } else { 0. };
    let h = down + if microsoft.is_some() { 296. } else { 264. };
    let (view, c) = frosted(rect(0., 0., W, h), 20.);
    label(&c, rect(0., 16., W, 22.), "Customize Player", &font(16., semibold()), &white(1.)).setAlignment(NSTextAlignment::Center);
    if cfg.is_supporter() {
        let looks = cfg.looks();
        let rows = card(&c, rect(12., 52., W - 24., 144.));
        label(&rows, rect(14., 15., 110., 18.), "Skin in Glint", &font(14., medium()), &white(1.));
        if looks.own_skin { chip(&rows, rect(116., 9., 72., 30.), "Remove", false, || { change(|l| l.own_skin = false); app().reskin(); }); }
        chip(&rows, rect(194., 9., 72., 30.), "Choose", false, || {
            let Some(file) = choose() else { return };
            match supporter::set_own_skin(&file) {
                Ok(()) => { change(|l| l.own_skin = true); app().reskin(); }
                Err(e) => app().notice("Couldn't use that skin", &e),
            }
        });
        hairline(&rows, 14., 48., W - 38.);
        label(&rows, rect(14., 63., 150., 18.), "Sparkles", &font(14., medium()), &white(1.));
        toggle(&rows, W - 24. - 12. - 51., 56.5, "Sparkles", looks.sparkles, |on| change(|l| l.sparkles = on));
        hairline(&rows, 14., 96., W - 38.);
        label(&rows, rect(14., 111., 150., 18.), "Snow", &font(14., medium()), &white(1.));
        toggle(&rows, W - 24. - 12. - 51., 104.5, "Snow", looks.snow, |on| change(|l| l.snow = on));
    } else {
        paragraph(&c, rect(20., 54., W - 40., 36.), supporter::PLAYER, 12.5, &white(0.8)).setAlignment(NSTextAlignment::Center);
        chip(&c, rect(16., 106., W - 32., 36.), "Support Glint", true, || app().show(Some(Panel::Supporter)));
    }
    label(&c, rect(20., down + 166., W - 40., 18.), "Skin in Minecraft", &font(14., medium()), &white(1.));
    paragraph(&c, rect(20., down + 187., W - 40., 34.), supporter::skin_note(account.map(|a| a.kind)), 12., &white(0.7));
    if let Some(a) = microsoft { chip(&c, rect(16., down + 214., W - 32., 34.), "Change Minecraft Skin", false, move || change_in_minecraft(a.clone())); }
    let link = flipped(rect(16., h - 38., W - 32., 28.));
    label(&link, rect(0., 5., W - 32., 18.), supporter::SKIN_HELP.0, &font(12.5, medium()), &amber()).setAlignment(NSTextAlignment::Center);
    press(&link, supporter::SKIN_HELP.0, || open_url(supporter::SKIN_HELP.1));
    c.addSubview(&link);
    Open { kind: Panel::Player, view, _handlers: vec![] }
}
fn choose() -> Option<PathBuf> {
    let panel = NSOpenPanel::openPanel(mtm());
    panel.setMessage(Some(&NSString::from_str("Choose a Minecraft skin (a PNG file)")));
    if panel.runModal() != NSModalResponseOK { return None; }
    panel.URLs().iter().next().and_then(|u| u.path()).map(|p| p.to_string().into())
}
/// Picks a skin for the account to wear in Minecraft, and asks before it's sent.
pub fn change_in_minecraft(a: Account) {
    if a.kind != Kind::Microsoft { return; }
    let Some(file) = choose() else { return };
    let (png, slim) = match supporter::skin_file(&file) { Ok(x) => x, Err(e) => return app().notice("Couldn't use that skin", &e) };
    let message = jobs::skin_question(&a, slim);
    let send = move || {
        let id = auth::client_id(&app().cfg.borrow().client_id);
        jobs::change_skin(&app().shared, id, a.clone(), png.clone(), slim);
    };
    app().alert_rows("Change your Minecraft skin?", &message, (290., 70.), vec![vec![
        AlertButton { text: "Cancel", color: amber(), weight: regular(), act: Box::new(|| {}) },
        AlertButton { text: "Change", color: amber(), weight: semibold(), act: Box::new(send) },
    ]], || {});
}
