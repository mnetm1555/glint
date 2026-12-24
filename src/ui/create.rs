//! The New Instance sheet: pick a version, get a Modrinth pack, or open a pack file.
use super::{Panel, app, mods::{count, get, load_icon}, panels::Open, widgets::*};
use crate::{core::{boost, config::{Instance, Loader}}, jobs::{self, Find, Pack, PackFrom, Results}};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::*;
use objc2_core_foundation::CGSize;
use objc2_foundation::*;
use std::{cell::{Cell, RefCell}, sync::atomic::Ordering::Relaxed};

const W: f64 = 580.;
const H: f64 = 440.;
const KINDS: [(&str, &str); 4] = [("release", "Releases"), ("snapshot", "Snapshots"), ("old_beta", "Betas"), ("old_alpha", "Alphas")];

struct Sheet {
    create: Retained<Flipped>,
    tabs: Retained<Flipped>,
    body: Retained<Flipped>,
    name: Retained<Field>,
    find: Retained<Field>,
    packs: Retained<Field>,
    list: RefCell<Option<Retained<List>>>,
}
thread_local! {
    static SHEET: RefCell<Option<Sheet>> = const { RefCell::new(None) };
    static TAB: Cell<usize> = const { Cell::new(0) };
    static SHOWN: Cell<[bool; 4]> = const { Cell::new([true, false, false, false]) };
    /// Whether the new instance gets the speed mods.
    static FAST: Cell<bool> = const { Cell::new(false) };
    /// Which speed mods it gets.
    static PICKS: Cell<boost::Picks> = const { Cell::new(boost::ALL) };
    static LOADER: Cell<Loader> = const { Cell::new(Loader::Fabric) };
    static CHOSEN: RefCell<Option<String>> = const { RefCell::new(None) };
    static PERCENT: RefCell<Option<Retained<NSTextField>>> = const { RefCell::new(None) };
}
fn white(a: f64) -> Retained<NSColor> { rgba(1., 1., 1., a) }
fn hide(f: &Field, hidden: bool) { if let Some(v) = unsafe { f.superview() } { v.setHidden(hidden); } }

pub fn build() -> Open {
    let (view, c) = frosted(rect(0., 0., W, H), 20.);
    fill(&c, &rgba(0.09, 0.09, 0.10, 0.45), 0.);
    let grabber = flipped(rect(W / 2. - 18., 6., 36., 5.));
    fill(&grabber, &white(0.3), 2.5);
    c.addSubview(&grabber);
    label(&c, rect(0., 22., W, 22.), "New Instance", &font(16., semibold()), &white(1.)).setAlignment(NSTextAlignment::Center);
    let bar = |x: f64, w: f64, text: &str, weight, side, act: fn()| {
        let v = flipped(rect(x, 16., w, 34.));
        label(&v, rect(0., 6., w, 22.), text, &font(16., weight), &amber()).setAlignment(side);
        press(&v, text, act);
        c.addSubview(&v);
        v
    };
    bar(20., 80., "Cancel", regular(), NSTextAlignment::Left, || app().show(Some(Panel::Instances)));
    let create_button = bar(W - 100., 80., "Create", semibold(), NSTextAlignment::Right, create);
    let tabs = flipped(rect(0., 52., W, 44.));
    c.addSubview(&tabs);
    let body = flipped(rect(0., 98., W, H - 98.));
    c.addSubview(&body);
    let name = field(&c, rect(20., 100., 330., 34.), "Name", false);
    let find = field(&c, rect(20., 142., 330., 34.), "Search versions", true);
    let packs = field(&c, rect(20., 98., W - 40., 34.), "Search Modrinth packs", true);
    let f = find.clone();
    find.on_type(move || SHEET.with(|s| if let Some(l) = s.borrow().as_ref().and_then(|s| s.list.borrow().clone()) { l.narrow(&f.stringValue().to_string()); show_hint(); }));
    packs.on_type(run_search);
    TAB.set(0);
    FAST.set(false);
    PICKS.set(boost::ALL);
    CHOSEN.with(|v| *v.borrow_mut() = None);
    jobs::update(&app().shared, |s| if let Pack::Failed(_) = s.pack { s.pack = Pack::None });
    SHEET.with(|s| *s.borrow_mut() = Some(Sheet { create: create_button, tabs, body, name, find, packs, list: RefCell::new(None) }));
    refresh();
    Open { kind: Panel::New, view, _handlers: vec![] }
}

fn run_search() {
    let text = SHEET.with(|s| s.borrow().as_ref().map(|s| s.packs.stringValue().to_string())).unwrap_or_default();
    jobs::search_mods(&app().shared, Find::Packs, text);
}

/// What Create will use: the picked version while it is listed, otherwise the first one listed.
fn version() -> Option<String> {
    let list = SHEET.with(|s| s.borrow().as_ref()?.list.borrow().clone())?;
    list.effective()
}
/// The hint in the name field is the name an unnamed instance gets.
fn show_hint() {
    let v = version();
    SHEET.with(|s| if let Some(s) = &*s.borrow() { s.name.setPlaceholderString(Some(&NSString::from_str(v.as_deref().unwrap_or("Name")))); });
}
fn create() {
    if TAB.get() != 0 { return; }
    let Some(v) = version() else { return };
    let name = SHEET.with(|s| s.borrow().as_ref().map(|s| s.name.stringValue().to_string())).unwrap_or_default();
    let i = Instance::new(&name, &v, LOADER.get());
    finish(i.clone());
    // Only if it was really made.
    if FAST.get() && i.loader != Loader::None && app().instance().is_some_and(|x| x.id == i.id) { jobs::boost(&app().shared, i, PICKS.get()); }
}
pub fn finish(i: Instance) {
    if let Err(e) = std::fs::create_dir_all(i.dir()) { return app().fail(&format!("Couldn't create the instance: {e}")); }
    app().settle();
    app().cfg.borrow_mut().add_instance(i);
    app().changed();
    app().show(None);
}
fn choose_file() {
    let panel = NSOpenPanel::openPanel(mtm());
    panel.setMessage(Some(&NSString::from_str("Choose a Modrinth pack (.mrpack)")));
    if panel.runModal() == NSModalResponseOK && let Some(p) = panel.URL().and_then(|u| u.path()) {
        jobs::install_pack(&app().shared, PackFrom::File(p.to_string().into()));
    }
}

/// Runs every frame while a pack installs.
pub fn progress() {
    let pack = app().shared.lock().unwrap().pack.clone();
    if let Pack::Working(_, p) = pack {
        PERCENT.with(|l| if let Some(l) = &*l.borrow() { set_text(l, &format!("{:.0}%", p.fraction() * 100.)); });
    }
}

pub fn refresh() {
    SHEET.with(|s| {
        let s = s.borrow();
        let Some(s) = s.as_ref() else { return };
        for v in s.tabs.subviews().iter() { v.removeFromSuperview(); }
        let offset = s.body.subviews().iter().find_map(|v| v.downcast::<NSScrollView>().ok()).map_or(0., |v| v.contentView().bounds().origin.y);
        for v in s.body.subviews().iter() { v.removeFromSuperview(); }
        let pack = app().shared.lock().unwrap().pack.clone();
        let tab = TAB.get();
        let busy = matches!(pack, Pack::Working(..));
        s.create.setHidden(tab != 0 || busy);
        hide(&s.name, tab != 0 || busy);
        hide(&s.find, tab != 0 || busy);
        hide(&s.packs, tab != 1 || busy);
        if let Pack::Working(title, p) = pack {
            centred(s, 90., &format!("Downloading {title}"), 16., &white(1.));
            let l = centred(s, 116., "0%", 14., &white(0.7));
            PERCENT.with(|x| *x.borrow_mut() = Some(l));
            chip(&s.body, rect(W / 2. - 60., 156., 120., 34.), "Cancel", false, move || p.cancel.store(true, Relaxed));
            return;
        }
        segmented(&s.tabs, rect(20., 6., W - 40., 32.), &["Custom", "Modrinth", "Import"], tab, |i| {
            TAB.set(i);
            if i == 1 { run_search(); }
            app().redraw();
        });
        let failed = if let Pack::Failed(e) = &pack { Some(e.as_str()) } else { None };
        match tab {
            0 => custom(s, offset),
            1 => packs(s, offset, failed),
            _ => {
                centred(s, 90., "Open a Fabric or NeoForge pack you exported or downloaded from Modrinth.", 14., &white(0.75));
                chip(&s.body, rect(W / 2. - 80., 124., 160., 34.), "Choose .mrpack File", true, choose_file);
                if let Some(e) = failed { centred(s, 174., e, 13., &amber()); }
            }
        }
    });
}
fn centred(s: &Sheet, y: f64, text: &str, size: f64, color: &NSColor) -> Retained<NSTextField> {
    let l = label(&s.body, rect(30., y, W - 60., 22.), text, &font(size, medium()), color);
    l.setAlignment(NSTextAlignment::Center);
    l
}

fn custom(s: &Sheet, offset: f64) {
    let (catalog, error) = { let st = app().shared.lock().unwrap(); (st.catalog.clone(), st.catalog_error.clone()) };
    let (shown, loader) = (SHOWN.get(), LOADER.get());
    let rows: Vec<Row> = catalog.iter().flat_map(|c| c.manifest.versions.iter().map(move |v| (c, v)))
        .filter(|(c, v)| KINDS.iter().zip(shown).any(|((k, _), on)| on && *k == v.kind) && c.supports(loader, &v.id))
        .map(|(_, v)| Row { id: v.id.clone(), date: v.release_time.get(..10).unwrap_or("").into() }).collect();
    let chosen = CHOSEN.with(|c| c.borrow().clone()).filter(|c| rows.iter().any(|r| r.id == *c));
    CHOSEN.with(|c| *c.borrow_mut() = chosen);

    if rows.is_empty() {
        let text = if catalog.is_some() { "No versions match.".into() } else { error.unwrap_or("Loading versions".into()) };
        paragraph(&s.body, rect(24., 92., 320., 60.), &text, 13., &white(0.75));
        *s.list.borrow_mut() = None;
    } else {
        let list = List::new(rows);
        let table = list.table();
        let scroll = scroller(rect(12., 86., 346., H - 98. - 94. - 50.), &table);
        s.body.addSubview(&scroll);
        list.narrow(&s.find.stringValue().to_string());
        table.scrollPoint(NSPoint::new(0., offset));
        *s.list.borrow_mut() = Some(list);
    }
    show_hint();

    let can = loader != Loader::None;
    let on = FAST.get() && can;
    let row = flipped(rect(12., H - 98. - 54., 346., 44.));
    let tick = flipped(rect(8., 11., 22., 22.));
    let paint = if on { amber() } else { white(0.16) };
    fill(&tick, &paint, 6.);
    if on { icon(&tick, rect(0., 0., 22., 22.), "checkmark", 12., &ink()); }
    row.addSubview(&tick);
    label(&row, rect(42., 4., 290., 18.), "Fast Mod", &font(14., medium()), &white(if can { 1. } else { 0.45 }));
    label(&row, rect(42., 23., 226., 16.), &if can { boost::note(PICKS.get()) } else { "Needs Fabric or NeoForge".into() }, &font(12., regular()), &white(if can { 0.65 } else { 0.4 }));
    let p = press(&row, "Fast Mod", move || if can { FAST.set(!FAST.get()); app().redraw(); });
    announce(&p, unsafe { NSAccessibilityCheckBoxRole }, on);
    if can {
        // Lies on top of the row, so it doesn't tick the box as well.
        let pick = flipped(rect(268., 0., 78., 44.));
        label(&pick, rect(0., 13., 66., 18.), "Choose", &font(14., medium()), &amber()).setAlignment(NSTextAlignment::Right);
        press(&pick, "Choose speed mods", move || app().pick_mods("Fast Mod", &boost::question(None, loader), "Done", PICKS.get(), |p| {
            PICKS.set(p);
            FAST.set(true);
            app().redraw();
        }));
        row.addSubview(&pick);
    }
    s.body.addSubview(&row);

    let section = |y: f64, title: &str, rows: Vec<(&str, bool, Box<dyn Fn()>)>| {
        label(&s.body, rect(384., y, 170., 16.), title, &font(12., regular()), &white(0.6));
        let c = card(&s.body, rect(370., y + 20., 190., rows.len() as f64 * 36.));
        for (i, (text, on, act)) in rows.into_iter().enumerate() {
            let r = flipped(rect(0., i as f64 * 36., 190., 36.));
            label(&r, rect(14., 9., 130., 18.), text, &font(14., regular()), &white(1.));
            if on { icon(&r, rect(156., 6., 24., 24.), "checkmark", 13., &amber()); }
            let p = press(&r, text, act);
            announce(&p, unsafe { NSAccessibilityCheckBoxRole }, on);
            c.addSubview(&r);
            if i > 0 { hairline(&c, 14., i as f64 * 36., 176.); }
        }
    };
    section(4., "SHOW", KINDS.iter().enumerate().map(|(i, (_, t))| (*t, shown[i], Box::new(move || {
        let mut s = SHOWN.get();
        s[i] = !s[i];
        SHOWN.set(s);
        app().redraw();
    }) as Box<dyn Fn()>)).collect());
    section(180., "MOD LOADER", Loader::ALL.into_iter().map(|l| (l.name(), loader == l, Box::new(move || {
        LOADER.set(l);
        app().redraw();
    }) as Box<dyn Fn()>)).collect());
}

fn packs(s: &Sheet, offset: f64, failed: Option<&str>) {
    let mut top = 44.;
    if let Some(e) = failed { centred(s, 40., e, 13., &amber()); top += 22.; }
    let results = app().shared.lock().unwrap().mods.results.clone();
    let hits = match results {
        Results::Loading => { centred(s, 130., "Loading packs", 14., &white(0.75)); return }
        Results::Failed(e) => { centred(s, 130., &e, 14., &white(0.75)); chip(&s.body, rect(W / 2. - 60., 164., 120., 34.), "Try Again", true, run_search); return }
        Results::Ready(h) if h.is_empty() => { centred(s, 130., "No packs found.", 14., &white(0.75)); return }
        Results::Ready(h) => h,
    };
    let doc = flipped(rect(0., 0., W, hits.len() as f64 * 68. + 12.));
    s.body.addSubview(&scroller(rect(0., top, W, H - 98. - top), &doc));
    doc.scrollPoint(NSPoint::new(0., offset));
    for (i, h) in hits.into_iter().enumerate() {
        let row = flipped(rect(0., i as f64 * 68., W, 68.));
        picture(&row, rect(20., 9., 50., 50.), load_icon(&h).as_deref());
        label(&row, rect(82., 8., 370., 19.), &h.title, &font(15., semibold()), &white(1.));
        label(&row, rect(82., 27., 370., 17.), &h.summary, &font(12.5, regular()), &white(0.7));
        label(&row, rect(82., 44., 370., 15.), &format!("{} downloads, by {}", count(h.downloads), h.author), &font(11., regular()), &white(0.5));
        get(&row, rect(W - 94., 20., 74., 28.), "GET", &format!("Get {}", h.title), move || jobs::install_pack(&app().shared, PackFrom::Modrinth(h.clone())));
        doc.addSubview(&row);
        hairline(&doc, 82., i as f64 * 68. + 68., W - 82.);
    }
}

// ---- Version table

#[derive(Clone)]
pub struct Row { id: String, date: String }
pub struct ListIvars { rows: RefCell<Vec<Row>>, all: RefCell<Vec<Row>>, table: RefCell<Option<Retained<NSTableView>>> }
define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlintVersionList"]
    #[ivars = ListIvars]
    struct List;
    unsafe impl NSObjectProtocol for List {}
    unsafe impl NSControlTextEditingDelegate for List {}
    unsafe impl NSTableViewDataSource for List {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn count(&self, _: &NSTableView) -> NSInteger { self.ivars().rows.borrow().len() as NSInteger }
    }
    unsafe impl NSTableViewDelegate for List {
        #[unsafe(method(tableViewSelectionDidChange:))]
        fn picked(&self, _: &NSNotification) {
            let Some(t) = self.ivars().table.borrow().clone() else { return };
            let Ok(row) = usize::try_from(t.selectedRow()) else { return };
            let Some(id) = self.ivars().rows.borrow().get(row).map(|r| r.id.clone()) else { return };
            CHOSEN.with(|c| *c.borrow_mut() = Some(id));
            show_hint();
            t.reloadData();
        }
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view(&self, _: &NSTableView, _: Option<&NSTableColumn>, row: NSInteger) -> Option<Retained<NSView>> {
            self.ivars().rows.borrow().get(row as usize).map(|r| self.cell(r))
        }
    }
);
impl List {
    fn new(rows: Vec<Row>) -> Retained<Self> {
        let l = List::alloc(mtm()).set_ivars(ListIvars { all: RefCell::new(rows.clone()), rows: RefCell::new(rows), table: RefCell::new(None) });
        unsafe { msg_send![super(l), init] }
    }
    fn effective(&self) -> Option<String> {
        let rows = self.ivars().rows.borrow();
        CHOSEN.with(|c| c.borrow().clone()).filter(|c| rows.iter().any(|r| r.id == *c)).or(rows.first().map(|r| r.id.clone()))
    }
    fn cell(&self, r: &Row) -> Retained<NSView> {
        let v = flipped(rect(0., 0., 330., 36.));
        let on = self.effective().as_ref() == Some(&r.id);
        if on { fill(&v, &rgba(0.46, 0.46, 0.50, 0.34), 8.); }
        label(&v, rect(12., 9., 170., 18.), &r.id, &font(14., if on { semibold() } else { regular() }), &white(1.));
        label(&v, rect(190., 9., 90., 17.), &r.date, &font(12.5, regular()), &white(0.6)).setAlignment(NSTextAlignment::Right);
        if on { icon(&v, rect(296., 6., 24., 24.), "checkmark", 13., &amber()); }
        Retained::into_super(v)
    }
    fn table(&self) -> Retained<NSTableView> {
        let table = NSTableView::initWithFrame(NSTableView::alloc(mtm()), rect(0., 0., 346., 200.));
        let column = NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm()), &NSString::from_str("version"));
        column.setWidth(330.);
        table.addTableColumn(&column);
        table.setHeaderView(None);
        table.setRowHeight(36.);
        table.setIntercellSpacing(CGSize::new(0., 0.));
        table.setBackgroundColor(&NSColor::clearColor());
        table.setStyle(NSTableViewStyle::Plain);
        table.setSelectionHighlightStyle(NSTableViewSelectionHighlightStyle::None);
        table.setAccessibilityLabel(Some(&NSString::from_str("Versions")));
        unsafe {
            table.setDataSource(Some(ProtocolObject::from_ref(self)));
            table.setDelegate(Some(ProtocolObject::from_ref(self)));
        }
        *self.ivars().table.borrow_mut() = Some(table.clone());
        table
    }
    fn narrow(&self, text: &str) {
        let q = text.trim().to_lowercase();
        *self.ivars().rows.borrow_mut() = self.ivars().all.borrow().iter().filter(|r| r.id.to_lowercase().contains(&q)).cloned().collect();
        if let Some(t) = &*self.ivars().table.borrow() { t.reloadData(); }
    }
}
