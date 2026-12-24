//! The Mods sheet. It stays in place and swaps its list, so typing in the search field isn't interrupted.
use super::{Panel, app, file_url, panels::Open, widgets::*};
use crate::{core::{config::{Instance, Loader}, mods::{self, Hit, Local}}, jobs::{self, Find, ModStatus, Results}};
use objc2::{AnyThread, rc::Retained};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::{cell::{Cell, RefCell}, collections::HashMap, path::PathBuf};

struct Sheet {
    list: Retained<Flipped>,
    head: Retained<Flipped>,
    search: Retained<Field>,
    inst: Instance,
}
thread_local! {
    static SHEET: RefCell<Option<Sheet>> = const { RefCell::new(None) };
    static TAB: Cell<usize> = const { Cell::new(0) };
    static ICONS: RefCell<HashMap<PathBuf, Retained<NSImage>>> = RefCell::default();
    static NOTICE: RefCell<Option<String>> = const { RefCell::new(None) };
}
const W: f64 = 580.;
const H: f64 = 440.;
const ROW: f64 = 68.;
const TOP: f64 = 142.;

fn white(a: f64) -> Retained<NSColor> { rgba(1., 1., 1., a) }

pub fn build() -> Open {
    let (view, c) = frosted(rect(0., 0., W, H), 20.);
    fill(&c, &rgba(0.09, 0.09, 0.10, 0.45), 0.);
    let grabber = flipped(rect(W / 2. - 18., 6., 36., 5.));
    fill(&grabber, &white(0.3), 2.5);
    c.addSubview(&grabber);
    label(&c, rect(20., 20., 200., 32.), "Mods", &font(26., bold()), &white(1.));
    let head = flipped(rect(0., 58., W, 32.));
    c.addSubview(&head);
    let search = field(&c, rect(20., 98., W - 40., 34.), "Search Modrinth", true);
    search.on_type(run_search);
    let list = flipped(rect(0., TOP, W, H - TOP));
    c.addSubview(&list);
    app().settle();
    let inst = app().instance().unwrap_or_else(|| Instance::first("", Loader::Fabric));
    let moddable = inst.loader != Loader::None;

    chip(&c, rect(W - 20. - 96., 20., 96., 30.), "Add File", false, add_file);
    NOTICE.with(|n| n.take());
    SHEET.with(|s| *s.borrow_mut() = Some(Sheet { list, head, search, inst }));
    if moddable { run_search(); }
    refresh();
    Open { kind: Panel::Mods, view, _handlers: vec![] }
}

fn run_search() {
    let Some((text, inst)) = SHEET.with(|s| s.borrow().as_ref().map(|s| (s.search.stringValue().to_string(), s.inst.clone()))) else { return };
    if !inst.version.is_empty() { jobs::search_mods(&app().shared, Find::Mods(inst), text); }
}

fn add_file() {
    let Some(inst) = app().instance() else { return };
    let Some((_, problem)) = choose_files(&inst) else { return };
    NOTICE.with(|n| *n.borrow_mut() = problem);
    TAB.set(1);
    app().redraw();
}
/// Asks for mod files and copies them into `inst`. Gives how many were added and the last problem.
fn choose_files(inst: &Instance) -> Option<(usize, Option<String>)> {
    let panel = NSOpenPanel::openPanel(mtm());
    panel.setAllowsMultipleSelection(true);
    panel.setMessage(Some(&NSString::from_str(&format!("Choose {} mods to add to {}", inst.loader.name(), inst.name))));
    if panel.runModal() != NSModalResponseOK { return None; }
    let (mut added, mut problem) = (0, None);
    for p in panel.URLs().iter().filter_map(|u| u.path()) {
        match mods::add_file(p.to_string().as_ref(), inst) { Ok(()) => added += 1, Err(e) => problem = Some(e) }
    }
    Some((added, problem))
}
/// Import Mods in an instance's menu. It works on any instance, not only the selected one.
pub fn import(inst: &Instance) {
    if inst.loader == Loader::None {
        return app().notice("No mod loader", &format!("{} can't run mods. Make a new instance with Fabric or NeoForge.", inst.name));
    }
    let Some((added, problem)) = choose_files(inst) else { return };
    let title = match added { 0 => "No mods added".into(), 1 => "1 mod added".into(), n => format!("{n} mods added") };
    app().notice(&title, &problem.unwrap_or(format!("Added to {}.", inst.name)));
}
fn report<T>(r: Result<T, String>) {
    NOTICE.with(|n| *n.borrow_mut() = r.err());
    app().redraw();
}

pub fn refresh() {
    SHEET.with(|s| {
        let s = s.borrow();
        let Some(s) = s.as_ref() else { return };
        for v in s.head.subviews().iter() { v.removeFromSuperview(); }
        segmented(&s.head, rect(20., 0., W - 40., 32.), &["Browse", "Installed"], TAB.get(), |i| { TAB.set(i); app().redraw(); });
        let offset = s.list.subviews().iter().find_map(|v| v.downcast::<NSScrollView>().ok())
            .map_or(0., |v| v.contentView().bounds().origin.y);
        for v in s.list.subviews().iter() { v.removeFromSuperview(); }

        let browse = TAB.get() == 0;
        if let Some(field) = unsafe { s.search.superview() } { field.setHidden(!browse || s.inst.loader == Loader::None); }
        // Installed has no search field, so its list starts where the field would be.
        let top = if browse { TOP } else { 98. };
        s.list.setFrame(rect(0., top, W, H - top));

        if s.inst.loader == Loader::None {
            message(s, "This instance has no mod loader, so it can't run mods.", Some(("Add Fabric", || {
                app().settle();
                { let mut c = app().cfg.borrow_mut(); let n = c.current; if let Some(i) = c.instances.get_mut(n) { i.loader = Loader::Fabric; } }
                app().changed();
                app().show(Some(Panel::Mods));
            })));
        } else if browse { show_results(s, offset) } else { show_local(s, offset) }
    });
}

fn message(s: &Sheet, text: &str, button: Option<(&str, fn())>) {
    let y = s.list.frame().size.height / 2. - 50.;
    paragraph(&s.list, rect(80., y, W - 160., 40.), text, 14., &white(0.75)).setAlignment(NSTextAlignment::Center);
    if let Some((t, f)) = button { chip(&s.list, rect(W / 2. - 70., y + 44., 140., 34.), t, true, f); }
}

fn column(s: &Sheet, height: f64, offset: f64) -> Retained<Flipped> {
    let size = s.list.frame().size;
    let doc = flipped(rect(0., 0., W, height.max(size.height)));
    let scroll = scroller(rect(0., 0., W, size.height), &doc);
    s.list.addSubview(&scroll);
    doc.scrollPoint(NSPoint::new(0., offset));
    doc
}

pub fn count(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..1_000_000 => format!("{}K", n / 1_000),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
}
pub fn load_icon(h: &Hit) -> Option<Retained<NSImage>> {
    let path = mods::icon_path(h.icon.as_ref()?);
    ICONS.with(|i| {
        if let Some(img) = i.borrow().get(&path) { return Some(img.clone()); }
        let img = NSImage::initWithContentsOfFile(NSImage::alloc(), &NSString::from_str(&path.to_string_lossy()))?;
        i.borrow_mut().insert(path, img.clone());
        Some(img)
    })
}
fn open_page(url: &str) {
    if url.starts_with("https://modrinth.com/") && let Some(u) = NSURL::URLWithString(&NSString::from_str(url)) {
        NSWorkspace::sharedWorkspace().openURL(&u);
    }
}

fn show_results(s: &Sheet, offset: f64) {
    let (results, status) = { let st = app().shared.lock().unwrap(); (st.mods.results.clone(), st.mods.status.clone()) };
    let hits = match results {
        Results::Loading => return message(s, "Loading mods", None),
        Results::Failed(e) => return message(s, &e, Some(("Try Again", run_search))),
        Results::Ready(h) if h.is_empty() => return message(s, &format!("No {} mods found for Minecraft {}.", s.inst.loader.name(), s.inst.version), None),
        Results::Ready(h) => h,
    };
    let have = mods::installed_keys(&s.inst);
    let of = |h: &Hit| status.get(&(s.inst.id.clone(), h.id.clone()));
    let extra = |h: &Hit| match of(h) { Some(ModStatus::Manual(m)) => m.len() as f64 * 44., _ => 0. };
    let doc = column(s, hits.iter().map(|h| ROW + extra(h)).sum::<f64>() + 12., offset);
    let mut y = 0.;
    for h in &hits {
        let row = flipped(rect(0., y, W, ROW + extra(h)));
        picture(&row, rect(20., 9., 50., 50.), load_icon(h).as_deref());
        label(&row, rect(82., 8., 370., 19.), &h.title, &font(15., semibold()), &white(1.));
        label(&row, rect(82., 27., 370., 17.), &h.summary, &font(12.5, regular()), &white(0.7));
        label(&row, rect(82., 44., 370., 15.), &format!("{} downloads, by {}", count(h.downloads), h.author), &font(11., regular()), &white(0.5));
        let place = rect(W - 20. - 74., 20., 74., 28.);
        match of(h) {
            Some(ModStatus::Working) => { label(&row, rect(W - 104., 26., 84., 17.), "Loading", &font(13., medium()), &white(0.6)).setAlignment(NSTextAlignment::Center); }
            Some(ModStatus::Manual(list)) => {
                let page = h.page.clone();
                get(&row, place, "PAGE", &format!("Open the page for {}", h.title), move || open_page(&page));
                for (i, m) in list.iter().enumerate() {
                    // The link sits under the mod it belongs to, required mods included.
                    let y = ROW + i as f64 * 44.;
                    label(&row, rect(82., y, 380., 16.), &format!("{}: {}", m.title, m.reason), &font(12., regular()), &amber());
                    let link = flipped(rect(82., y + 17., 400., 18.));
                    label(&link, rect(0., 0., 400., 16.), &m.page, &font(12., medium()), &rgba(0.25, 0.61, 1.0, 1.));
                    let page = m.page.clone();
                    press(&link, &format!("Open {}", m.page), move || open_page(&page));
                    row.addSubview(&link);
                }
            }
            _ if have.contains(&h.id) => { icon(&row, place, "checkmark", 15., &white(0.6)); }
            _ => {
                let (hit, inst) = (h.clone(), s.inst.clone());
                get(&row, place, "GET", &format!("Get {}", h.title), move || jobs::install_mod(&app().shared, hit.clone(), inst.clone()));
            }
        }
        doc.addSubview(&row);
        y += ROW + extra(h);
        hairline(&doc, 82., y, W - 82.);
    }
}
/// The App Store's capsule button.
pub fn get(parent: &NSView, frame: NSRect, text: &str, spoken: &str, action: impl Fn() + 'static) {
    let v = flipped(frame);
    fill(&v, &rgba(0.46, 0.46, 0.50, 0.36), 14.);
    label(&v, rect(0., 5., frame.size.width, 18.), text, &font(14., bold()), &amber()).setAlignment(NSTextAlignment::Center);
    parent.addSubview(&v);
    press(&v, spoken, action);
}

fn show_local(s: &Sheet, offset: f64) {
    let mut y = 0.;
    let notice = NOTICE.with(|n| n.borrow().clone());
    let all = mods::local(&s.inst);
    let missing = mods::missing(&s.inst);
    if all.is_empty() && notice.is_none() && missing.is_empty() {
        return message(s, &format!("No mods for Minecraft {} yet.", s.inst.version), None);
    }
    let doc = column(s, all.len() as f64 * 56. + missing.len() as f64 * 44. + if notice.is_some() { 30. } else { 0. } + 12., offset);
    if let Some(n) = notice {
        label(&doc, rect(20., 4., W - 40., 17.), &n, &font(12.5, medium()), &amber());
        y += 30.;
    }
    for m in missing {
        label(&doc, rect(20., y + 4., W - 40., 16.), &format!("{}: {}", m.title, m.reason), &font(12.5, medium()), &amber());
        let link = flipped(rect(20., y + 21., W - 40., 18.));
        label(&link, rect(0., 0., W - 40., 16.), &m.page, &font(12., medium()), &rgba(0.25, 0.61, 1.0, 1.));
        let page = m.page.clone();
        press(&link, &format!("Open {page}"), move || open_page(&page));
        doc.addSubview(&link);
        y += 44.;
    }
    for m in all {
        let row = flipped(rect(0., y, W, 56.));
        let a = if m.enabled { 1. } else { 0.5 };
        label(&row, rect(20., 9., 380., 19.), &m.title, &font(15., semibold()), &white(a));
        label(&row, rect(20., 29., 380., 16.), &m.detail, &font(12., regular()), &white(0.6 * a));
        let it = m.clone();
        toggle(&row, W - 20. - 51. - 44., 12.5, &m.title, m.enabled, move |on| report(mods::set_enabled(&it, on)));
        let x = flipped(rect(W - 20. - 30., 10., 36., 36.));
        icon(&x, rect(0., 0., 36., 36.), "trash", 14., &red());
        press(&x, &format!("Remove {}", m.title), move || confirm(&m));
        row.addSubview(&x);
        doc.addSubview(&row);
        y += 56.;
        hairline(&doc, 20., y, W - 20.);
    }
}
fn confirm(m: &Local) {
    let file = m.file.clone();
    app().alert(&format!("Remove {}?", m.title), "The file moves to the Trash.", "Remove", move || {
        let r = NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&file_url(&file), None);
        report(r.map_err(|e| e.localizedDescription().to_string()));
    });
}
