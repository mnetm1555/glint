mod create;
mod login;
mod mods;
mod panels;
mod supporter;
mod widgets;

use crate::{access, core::{auth, boost::{self, Picks}, config::{Account, Config, Instance, Loader}, folder, install, paths, supporter as thanks}, jobs::{self, Login, Pack, Shared, Status}};
use block2::RcBlock;
use objc2::{DefinedClass, AnyThread, MainThreadOnly, define_class, msg_send, rc::Retained, runtime::ProtocolObject, sel};
use objc2_app_kit::*;
use objc2_core_foundation::CGSize;
use objc2_foundation::*;
use objc2_quartz_core::*;
use crate::{eggs::{self, Eggs, Key}, skin::{self, Pose, Skin, Stand}};
use std::{cell::{Cell, OnceCell, RefCell}, rc::Rc, sync::atomic::Ordering::Relaxed, time::Instant};
use widgets::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Panel { Instances, New, Accounts, Settings, Access, Mods, Microsoft, Ely, Supporter, Player }

/// One window, alive for the whole run. Only ever touched from the main thread.
struct AlertButton<'a> { text: &'a str, color: Retained<NSColor>, weight: f64, act: Box<dyn Fn()> }

pub struct App {
    java_asked: Cell<bool>,
    folder_asked: Cell<bool>,
    pub cfg: RefCell<Config>,
    pub shared: Shared,
    window: Retained<NSWindow>,
    root: Retained<Root>,
    shade: Retained<CAGradientLayer>,
    numerals: Retained<NSTextField>,
    loader: Retained<NSTextField>,
    player: Retained<NSView>,
    skin: RefCell<Skin>,
    skin_of: RefCell<Option<Account>>,
    version: Pill,
    play: Pill,
    play_fill: Retained<Flipped>,
    gear: Pill,
    mods: Pill,
    alert: RefCell<Option<Retained<Flipped>>>,
    heart: Pill,
    dots: Pill,
    account: Pill,
    account_face: RefCell<Option<Retained<NSView>>>,
    badge: Retained<Flipped>,
    /// The background on screen, and the skin changes already drawn.
    scene: Cell<usize>,
    skins_seen: Cell<u64>,
    toast: Pill,
    toast_dismissed: RefCell<Option<Status>>,
    pub open: RefCell<Option<panels::Open>>,
    rebuild: Cell<bool>,
    revision: Cell<u64>,
    yaw: Cell<f32>,
    look: Cell<(f32, f32)>,
    eggs: Cell<Eggs>,
    death: RefCell<Option<Retained<Flipped>>>,
    /// Where the player goes. Their view covers the whole window while blocks fly.
    player_frame: Cell<NSRect>,
    look_at: Cell<(f32, f32)>,
    last_pose: Cell<(i32, i32, i32, i32)>,
    started: Instant,
    hidden_for_game: Cell<bool>,
}
pub struct Pill { glass: Retained<NSVisualEffectView>, content: Retained<Flipped>, title: Retained<NSTextField>, icon: Retained<NSImageView>, press: Retained<Press> }

thread_local!(static APP: OnceCell<&'static App> = const { OnceCell::new() });
pub fn app() -> &'static App { APP.with(|a| *a.get().expect("the app is set up before anything calls it")) }

define_class!(
    // The backdrop. Dragging it turns the player and clicking it closes an open panel.
    // Clicks on the empty parts of a panel arrive here too, and must leave the panel open.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlintRoot"]
    // Where the mouse was during a drag that turns the player.
    #[ivars = Cell<Option<f64>>]
    struct Root;
    impl Root {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool { true }
        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, s: NSSize) {
            let _: () = unsafe { msg_send![super(self), setFrameSize: s] };
            APP.with(|a| if let Some(a) = a.get() { a.layout() });
        }
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, e: &NSEvent) {
            self.window().unwrap().makeFirstResponder(None);
            let at = self.convertPoint_fromView(e.locationInWindow(), None);
            let inside = app().open.borrow().as_ref().is_some_and(|o| NSPointInRect(at, o.view.frame()));
            self.ivars().set((!inside).then_some(at.x));
            // The canvas around the player is wider than they are.
            let f = app().player_frame.get();
            let body = rect(f.origin.x + f.size.width * 0.18, f.origin.y, f.size.width * 0.64, f.size.height * skin::FEET as f64);
            if !inside && NSPointInRect(at, body) && !reduce_motion() {
                app().egg(|e| e.click(Instant::now()));
            }
            if !inside { app().show(None); }
        }
        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, e: &NSEvent) {
            let x = self.convertPoint_fromView(e.locationInWindow(), None).x;
            let Some(from) = self.ivars().get() else { return };
            self.ivars().set(Some(x));
            let by = (x - from) as f32 * 0.012;
            app().yaw.set(app().yaw.get() + by);
            if !reduce_motion() { app().egg(|g| g.turn(by, Instant::now())); }
        }
        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, e: &NSEvent) {
            let p = self.convertPoint_fromView(e.locationInWindow(), None);
            let s = self.bounds().size;
            if app().open.borrow().is_none() && !reduce_motion() { app().egg(|g| g.shake((p.x / s.width) as f32, Instant::now())); }
            app().look_at.set((((p.x / s.width - 0.5) * 1.5) as f32, ((p.y / s.height - 0.38) * 0.9) as f32));
        }
        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _: &NSEvent) { app().look_at.set((0.0, 0.0)); }
        #[unsafe(method(cancelOperation:))]
        fn cancel(&self, _: Option<&objc2::runtime::AnyObject>) { app().escape(); }
    }
);

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlintDelegate"]
    struct Delegate;
    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish(&self, _: &NSNotification) { App::build(); }
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn quit_with_window(&self, _: &NSApplication) -> bool { true }
        #[unsafe(method(applicationWillTerminate:))]
        fn will_quit(&self, _: &NSNotification) { app().save(); }
    }
);

pub fn run() {
    let ns = NSApplication::sharedApplication(mtm());
    let delegate: Retained<Delegate> = unsafe { msg_send![super(Delegate::alloc(mtm()).set_ivars(())), init] };
    ns.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    ns.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    ns.setMainMenu(Some(&menu()));
    ns.run();
}

fn menu() -> Retained<NSMenu> {
    let bar = NSMenu::new(mtm());
    let sub = |title: &str, items: &[(&str, Option<objc2::runtime::Sel>, &str)]| {
        let m = NSMenu::initWithTitle(NSMenu::alloc(mtm()), &NSString::from_str(title));
        for (t, action, key) in items {
            if t.is_empty() { m.addItem(&NSMenuItem::separatorItem(mtm())); continue; }
            unsafe { m.addItemWithTitle_action_keyEquivalent(&NSString::from_str(t), *action, &NSString::from_str(key)); }
        }
        let holder = NSMenuItem::new(mtm());
        holder.setSubmenu(Some(&m));
        bar.addItem(&holder);
    };
    sub("Glint", &[("About Glint", Some(sel!(orderFrontStandardAboutPanel:)), ""), ("", None, ""),
        ("Hide Glint", Some(sel!(hide:)), "h"), ("Quit Glint", Some(sel!(terminate:)), "q")]);
    // Without an Edit menu, ⌘V does nothing in text fields.
    sub("Edit", &[("Undo", Some(sel!(undo:)), "z"), ("Cut", Some(sel!(cut:)), "x"), ("Copy", Some(sel!(copy:)), "c"),
        ("Paste", Some(sel!(paste:)), "v"), ("Select All", Some(sel!(selectAll:)), "a")]);
    sub("Window", &[("Minimize", Some(sel!(performMiniaturize:)), "m"), ("Close", Some(sel!(performClose:)), "w")]);
    bar
}

fn pill(root: &NSView, icon_name: &str, size: f64, round: bool, label_text: &str, action: impl Fn() + 'static) -> (Pill, Retained<Flipped>) {
    let (glass, content) = frosted(rect(0., 0., 100., size), if round { size / 2. } else { 14. });
    let icon = icon(&content, rect(0., 0., size, size), icon_name, size * 0.32, &rgba(1., 1., 1., 0.95));
    let title = label(&content, rect(size, 0., 10., 20.), "", &font(15., semibold()), &rgba(1., 1., 1., 1.));
    let press = press(&content, label_text, action);
    root.addSubview(&glass);
    (Pill { glass, content: content.clone(), title, icon, press }, content)
}

const DOCK: f64 = 56.0;

impl App {
    fn build() {
        mark("launch finished");
        let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable | NSWindowStyleMask::FullSizeContentView;
        let frame = rect(0., 0., 1040., 660.);
        let window = unsafe {
            let w = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm()), frame, style, NSBackingStoreType::Buffered, false);
            w.setReleasedWhenClosed(false);
            w
        };
        window.setTitle(&NSString::from_str("Glint"));
        window.setTitlebarAppearsTransparent(true);
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setContentMinSize(CGSize::new(860., 620.));
        window.setAppearance(NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }).as_deref());

        let root: Retained<Root> = unsafe { msg_send![super(Root::alloc(mtm()).set_ivars(Cell::new(None))), initWithFrame: frame] };
        root.setWantsLayer(true);
        let cfg = Config::load();
        let scene = thanks::scene(cfg.looks().scene);
        let backdrop = NSData::with_bytes(thanks::SCENES[scene].picture);
        let shade = CAGradientLayer::new();
        if let (Some(l), Some(i)) = (root.layer(), NSImage::initWithData(NSImage::alloc(), &backdrop)) {
            unsafe { l.setContents(Some(&i)); }
            l.setContentsGravity(unsafe { kCAGravityResizeAspectFill });
            l.setMasksToBounds(true);
            // Darkens the grass a little so the bar and its labels stand out.
            let (clear, dark) = (rgba(0.03, 0.06, 0.04, 0.0).CGColor(), rgba(0.03, 0.06, 0.04, 0.55).CGColor());
            let colors = NSArray::from_slice(&[clear.as_ref() as &objc2::runtime::AnyObject, dark.as_ref()]);
            unsafe { shade.setColors(Some(&colors)); }
            shade.setStartPoint(NSPoint::new(0.5, 0.55));
            shade.setEndPoint(NSPoint::new(0.5, 1.0));
            l.addSublayer(&shade);
        }

        mark("backdrop");
        let white = rgba(1., 1., 1., 0.96);
        let loader = label(&root, rect(0., 0., 10., 26.), "", &rounded(20., semibold()), &white);
        loader.setAlignment(NSTextAlignment::Center);
        let numerals = label(&root, rect(0., 0., 10., 140.), "", &rounded(120., semibold()), &white);
        numerals.setAlignment(NSTextAlignment::Center);

        let player = NSView::initWithFrame(NSView::alloc(mtm()), rect(0., 0., 300., 480.));
        player.setWantsLayer(true);
        player.setAccessibilityElement(false);
        root.addSubview(&player);

        let (version, _) = pill(&root, "chevron.up", DOCK, false, "Choose instance", || app().toggle(Panel::Instances));
        let (play, play_content) = pill(&root, "play.fill", DOCK, false, "Play", || app().press_play());
        play.press.setKeyEquivalent(&NSString::from_str("\r"));
        let play_fill = flipped(rect(0., 0., 0., DOCK));
        fill(&play_fill, &amber(), 0.);
        play_content.addSubview_positioned_relativeTo(&play_fill, NSWindowOrderingMode::Below, None);
        let (gear, _) = pill(&root, "gearshape.fill", DOCK, true, "Settings", || app().toggle(Panel::Settings));
        let (mods, _) = pill(&root, "puzzlepiece.extension.fill", DOCK, true, "Mods", || app().toggle(Panel::Mods));
        gear.press.setKeyEquivalent(&NSString::from_str(","));
        gear.press.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        let (account, _) = pill(&root, "person.crop.circle.badge.plus", 40., true, "Accounts", || app().toggle(Panel::Accounts));
        account.title.setFont(Some(&font(14., semibold())));
        let (heart, _) = pill(&root, "heart.fill", 40., true, "Support Glint", || app().toggle(Panel::Supporter));
        let (dots, _) = pill(&root, "ellipsis", 40., true, "More", || {
            app().show(None);
            // New features that belong to the player go here, one row each.
            app().menu(&app().dots.glass, vec![("Customize Player", "tshirt.fill", Box::new(|| app().show(Some(Panel::Player))))]);
        });
        let badge = flipped(rect(0., 11., 72., 18.));
        fill(&badge, &supporter::gold(), 9.);
        label(&badge, rect(0., 2., 72., 14.), "Supporter", &font(10.5, bold()), &ink()).setAlignment(NSTextAlignment::Center);
        account.content.addSubview(&badge);
        account.content.addSubview(&account.press);
        let (toast, _) = pill(&root, "exclamationmark.triangle.fill", 44., false, "Open the game log", || {
            NSWorkspace::sharedWorkspace().openURL(&file_url(&paths::game_log()));
            app().dismiss_toast();
        });
        toast.title.setFont(Some(&font(13., medium())));
        toast.glass.setHidden(true);

        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), frame,
                NSTrackingAreaOptions::MouseMoved | NSTrackingAreaOptions::MouseEnteredAndExited
                    | NSTrackingAreaOptions::ActiveInKeyWindow | NSTrackingAreaOptions::InVisibleRect,
                Some(&root), None)
        };
        root.addTrackingArea(&area);
        window.setContentView(Some(&root));
        mark("views");

        access::choose(cfg.calm, cfg.contrast);
        restyle();
        let shared = Shared::default();
        jobs::check_folder(&shared);
        jobs::load_catalog(&shared);
        if let Some(i) = cfg.instance(None) { jobs::warm_up(i); }
        let app = Box::leak(Box::new(App {
            cfg: RefCell::new(cfg), shared, window, root, shade, numerals, loader, player,
            skin: RefCell::new(Skin::generated("")), skin_of: RefCell::new(None),
            version, play, play_fill, gear, mods, alert: RefCell::new(None), java_asked: Cell::new(false), folder_asked: Cell::new(false), heart, dots, account, account_face: RefCell::new(None), badge, scene: Cell::new(scene), skins_seen: Cell::new(0),
            toast, toast_dismissed: RefCell::new(None), open: RefCell::new(None),
            rebuild: Cell::new(false), revision: Cell::new(u64::MAX),
            yaw: Cell::new(skin::FRONT), look: Cell::new((0., 0.)), eggs: Default::default(), death: RefCell::new(None), player_frame: Default::default(), look_at: Cell::new((0., 0.)),
            last_pose: Cell::new((i32::MAX, 0, 0, 0)), started: Instant::now(), hidden_for_game: Cell::new(false),
        }));
        APP.with(|a| a.set(app).ok());
        Self::listen_for_code();
        app.refresh();
        mark("labels");
        app.tick();
        mark("player");
        app.window.center();
        app.window.setFrameAutosaveName(&NSString::from_str("Main"));
        app.window.makeKeyAndOrderFront(None);
        app.window.makeFirstResponder(None);
        NSApplication::sharedApplication(mtm()).activate();
        mark("window ordered in");
        let block = RcBlock::new(|_| crate::ui::app().tick());
        unsafe {
            let t = NSTimer::timerWithTimeInterval_repeats_block(1. / 30., true, &block);
            // Common modes keep the player moving while a button or slider is held.
            NSRunLoop::currentRunLoop().addTimer_forMode(&t, NSRunLoopCommonModes);
        }
    }

    pub fn save(&self) {
        if let Err(e) = self.cfg.borrow().save() { eprintln!("{e}"); }
    }
    /// Panels are rebuilt on the next frame: the click that asked for it may still be running.
    pub fn changed(&self) { self.save(); self.rebuild.set(true); }

    pub fn redraw(&self) { self.rebuild.set(true); }
    /// Reads the player's skin again on the next frame.
    pub fn reskin(&self) {
        if let Some(v) = self.account_face.take() { v.removeFromSuperview(); }
        self.rebuild.set(true);
    }
    fn set_scene(&self, n: usize) {
        if self.scene.replace(n) == n { return; }
        let data = NSData::with_bytes(thanks::SCENES[n].picture);
        if let (Some(l), Some(i)) = (self.root.layer(), NSImage::initWithData(NSImage::alloc(), &data)) {
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            unsafe { l.setContents(Some(&i)); }
            CATransaction::commit();
        }
    }

    /// The selected instance, or one with the newest release until something is chosen.
    pub fn instance(&self) -> Option<Instance> {
        let latest = self.shared.lock().unwrap().catalog.as_ref().map(|c| c.manifest.latest.release.clone());
        self.cfg.borrow().instance(latest.as_deref())
    }
    /// Writes that automatic first instance down, so later releases don't change it.
    pub fn settle(&self) {
        if self.cfg.borrow().instances.is_empty() && let Some(i) = self.instance() {
            self.cfg.borrow_mut().add_instance(i);
            self.save();
        }
    }
    /// Shows a problem in the banner above the bar.
    pub fn fail(&self, text: &str) {
        jobs::update(&self.shared, |s| if !s.status.busy() { s.status = Status::Failed(text.into()) });
        *self.toast_dismissed.borrow_mut() = None;
    }

    fn press_play(&self) {
        // Return presses Play, but on the death screen it means Respawn.
        if self.eggs.get().died(Instant::now()).is_some() { return self.egg(|e| e.respawn(Instant::now())); }
        let status = self.shared.lock().unwrap().status.clone();
        if matches!(status, Status::Installing | Status::Moving) { return jobs::cancel_install(&self.shared); }
        if status.busy() { return; }
        let Some(account) = self.cfg.borrow().account().cloned() else { return self.show(Some(Panel::Accounts)) };
        let Some(inst) = self.instance() else { return jobs::load_catalog(&self.shared) };
        // A mod can arrive before one it needs, so starting halfway could crash the game.
        if jobs::is_boosting(&self.shared, &inst) { return self.notice("Adding speed mods", "Wait a few seconds, then press Play."); }
        self.show(None);
        self.settle();
        *self.toast_dismissed.borrow_mut() = None;
        jobs::play(&self.shared, self.cfg.borrow().clone(), account, inst);
    }
    fn dismiss_toast(&self) {
        *self.toast_dismissed.borrow_mut() = Some(self.shared.lock().unwrap().status.clone());
        self.rebuild.set(true);
    }

    pub fn toggle(&self, p: Panel) {
        let same = self.open.borrow().as_ref().is_some_and(|o| o.kind == p);
        self.show(if same { None } else { Some(p) });
    }
    pub fn show(&self, p: Option<Panel>) {
        if let Some(old) = self.open.take() {
            if matches!(old.kind, Panel::Microsoft | Panel::Ely) { login::closed(); }
            if old.kind == Panel::Supporter { supporter::closed(); }
            let v = old.view.clone();
            // Holding `old` until the fade ends also keeps its click handlers valid.
            let old = RefCell::new(Some(old));
            animate_then(0.16, move || v.animator_alpha(0.0), move || if let Some(o) = old.take() { o.view.removeFromSuperview() });
        }
        if let Some(p) = p {
            if p == Panel::Microsoft && let Some(id) = auth::client_id(&self.cfg.borrow().client_id) { jobs::sign_in(&self.shared, id); }
            let o = panels::build(p);
            self.root.addSubview(&o.view);
            let f = self.panel_frame(p, o.view.frame().size);
            let from = if matches!(p, Panel::Accounts | Panel::Player) { -14. } else { 14. };
            o.view.setFrame(rect(f.origin.x, f.origin.y + from, f.size.width, f.size.height));
            o.view.setAlphaValue(0.0);
            let v = o.view.clone();
            animate(0.34, || { v.animator_frame(f); v.animator_alpha(1.0); });
            *self.open.borrow_mut() = Some(o);
        }
    }
    pub fn stop_typing(&self) { self.window.makeFirstResponder(None); }
    fn panel_frame(&self, p: Panel, s: NSSize) -> NSRect {
        let b = self.root.bounds().size;
        let above = b.height - 28. - DOCK - 12. - s.height;
        match p {
            Panel::Instances => rect(self.version.glass.frame().origin.x, above, s.width, s.height),
            Panel::Settings | Panel::Access => { let g = self.gear.glass.frame(); rect(g.origin.x + g.size.width - s.width, above, s.width, s.height) }
            Panel::Mods | Panel::New | Panel::Microsoft | Panel::Ely | Panel::Supporter => rect((b.width - s.width) / 2., above, s.width, s.height),
            Panel::Accounts | Panel::Player => rect(b.width - 16. - s.width, 64., s.width, s.height),
        }
    }

    fn layout(&self) {
        let b = self.root.bounds().size;
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.shade.setFrame(self.root.bounds());
        CATransaction::commit();
        self.loader.setFrame(rect(0., 48., b.width, 28.));
        self.numerals.setFrame(rect(0., 62., b.width, 142.));
        // The player overlaps the bottom of the numerals, as on an iOS 17 lock screen.
        let feet = b.height - 118.;
        let ph = (feet - 164.) / (skin::FEET as f64 - 0.04);
        let pw = ph * 0.72;
        self.player_frame.set(rect((b.width - pw) / 2., feet - ph * skin::FEET as f64, pw, ph));
        self.last_pose.set((i32::MAX, 0, 0, 0));

        let (vw, pw, gap) = (190., 210., 10.);
        let y = b.height - 28. - DOCK;
        let x = (b.width - vw - pw - DOCK * 2. - gap * 3.) / 2.;
        self.version.glass.setFrame(rect(x, y, vw, DOCK));
        self.version.icon.setFrame(rect(vw - 44., 0., 32., DOCK));
        self.version.title.setFrame(rect(22., 18., vw - 66., 20.));
        self.play.glass.setFrame(rect(x + vw + gap, y, pw, DOCK));
        self.mods.glass.setFrame(rect(x + vw + pw + gap * 2., y, DOCK, DOCK));
        self.gear.glass.setFrame(rect(x + vw + pw + DOCK + gap * 3., y, DOCK, DOCK));
        self.place_play();
        let name_w = self.account.title.intrinsicContentSize().width.min(200.) + 4.;
        let badge_w = if self.badge.isHidden() { 0. } else { 78. };
        self.badge.setFrameOrigin(NSPoint::new(40. + name_w + 6., 11.));
        let aw = 40. + name_w + 16. + badge_w;
        self.dots.glass.setFrame(rect(b.width - 56., 14., 40., 40.));
        self.account.glass.setFrame(rect(b.width - 64. - aw, 14., aw, 40.));
        self.heart.glass.setFrame(rect(b.width - 64. - aw - 48., 14., 40., 40.));
        self.account.title.setFrame(rect(41., 11., name_w, 18.));
        let tw = (self.toast.title.intrinsicContentSize().width + 66.).min(b.width - 60.);
        self.toast.glass.setFrame(rect((b.width - tw) / 2., y - 56., tw, 44.));
        self.toast.title.setFrame(rect(44., 14., tw - 60., 17.));
        if let Some(o) = &*self.open.borrow() { o.view.setFrame(self.panel_frame(o.kind, o.view.frame().size)); }
    }
    fn place_play(&self) {
        let w = self.play.title.intrinsicContentSize().width.min(160.).ceil() + 8.;
        let x = (self.play.glass.frame().size.width - w - 26.) / 2.;
        self.play.icon.setFrame(rect(x - 4., 0., 24., DOCK));
        self.play.title.setFrame(rect(x + 26., 18., w, 20.));
    }

    /// Brings every label in line with the config and the running jobs.
    fn refresh(&self) {
        let mut packed = None;
        let (status, login) = { let s = self.shared.lock().unwrap(); (s.status.clone(), s.login.clone()) };
        if let Login::Done(a) = login {
            jobs::cancel_sign_in(&self.shared);
            self.cfg.borrow_mut().add(a);
            self.save();
            if self.open.borrow().as_ref().is_some_and(|o| matches!(o.kind, Panel::Microsoft | Panel::Ely)) { self.show(None); }
        }
        if let Pack::Done(i) = self.shared.lock().unwrap().pack.clone() { packed = Some(i); }
        if let Some(i) = packed {
            jobs::update(&self.shared, |s| s.pack = Pack::None);
            create::finish(i);
        }
        let looks = self.cfg.borrow().looks();
        let ours = self.cfg.borrow().is_supporter();
        self.set_scene(thanks::scene(looks.scene));
        let play = supporter::paint(looks.paint);
        self.heart.icon.setContentTintColor(Some(&*if ours { supporter::gold() } else { rgba(1., 1., 1., 0.95) }));
        self.badge.setHidden(!ours);
        let changes = self.shared.lock().unwrap().skin_changes;
        if self.skins_seen.replace(changes) != changes { self.reskin(); }
        let inst = self.instance();
        let account = self.cfg.borrow().account().cloned();
        let shown = inst.as_ref().map(|i| i.version.clone()).unwrap_or_default();
        set_text(&self.numerals, &shown);
        // Snapshot names are long; shrink them to fit beside nothing else.
        self.numerals.setFont(Some(&rounded(if shown.len() > 9 { 64. } else { 120. }, semibold())));
        set_text(&self.loader, &inst.as_ref().map_or(String::new(), |i| {
            let name = if i.name == i.version { "Minecraft" } else { &i.name };
            if i.loader == Loader::None { name.to_string() } else { format!("{name} with {}", i.loader.name()) }
        }));
        set_text(&self.version.title, inst.as_ref().map_or("Loading versions", |i| &i.name));

        let installed = inst.as_ref().is_some_and(|i| install::is_installed(i));
        let (text, symbol_name) = match &status {
            Status::Idle | Status::Failed(_) => (if installed { "Play" } else { "Install and Play" }, if installed { "play.fill" } else { "arrow.down" }),
            Status::Preparing => ("Preparing", "hourglass"),
            Status::Installing => ("Downloading", "xmark"),
            Status::Starting => ("Starting", "hourglass"),
            Status::Playing => ("Playing", "gamecontroller.fill"),
            Status::Moving => ("Moving files", "xmark"),
        };
        let ready = !status.busy();
        set_text(&self.play.title, text);
        self.play.press.setAccessibilityLabel(Some(&NSString::from_str(match status { Status::Installing => "Cancel download", Status::Moving => "Stop moving files", _ => text })));
        self.play.icon.setImage(symbol(symbol_name, 17., bold()).as_deref());
        let fg = if ready { ink() } else { rgba(1., 1., 1., 1.) };
        self.play.title.setTextColor(Some(&fg));
        self.play.icon.setContentTintColor(Some(&fg));
        let stoppable = matches!(status, Status::Installing | Status::Moving);
        self.play.press.setEnabled(ready || stoppable);
        self.play_fill.setHidden(!ready && !stoppable);
        let bar = if ready { play } else { play.colorWithAlphaComponent(0.45) };
        fill(&self.play_fill, &bar, 0.);
        if ready { self.play_fill.setFrame(rect(0., 0., 210., DOCK)); }

        set_text(&self.account.title, account.as_ref().map_or("Add account", |a| &a.name));
        if *self.skin_of.borrow() != account || self.account_face.borrow().is_none() {
            let own = looks.own_skin.then(|| Skin::load(&thanks::own_skin())).flatten();
            let skin = own.unwrap_or_else(|| skin_for(account.as_ref()));
            if let Some(v) = self.account_face.take() { v.removeFromSuperview(); }
            self.account.icon.setHidden(account.is_some());
            if account.is_some() {
                let content = &self.account.content;
                let v = avatar(content, 9., 8., 24., &skin.face());
                content.addSubview(&self.account.press);
                *self.account_face.borrow_mut() = Some(v);
            }
            *self.skin.borrow_mut() = skin;
            *self.skin_of.borrow_mut() = account;
            self.last_pose.set((i32::MAX, 0, 0, 0));
        }

        let failure = match &status {
            Status::Failed(e) if self.toast_dismissed.borrow().as_ref() != Some(&status) => Some(e),
            _ => None,
        };
        self.toast.glass.setHidden(failure.is_none());
        if let Some(e) = failure { set_text(&self.toast.title, e); }

        if status == Status::Playing && self.cfg.borrow().hide_while_playing && !self.hidden_for_game.replace(true) {
            NSApplication::sharedApplication(mtm()).hide(None);
        } else if ready && self.hidden_for_game.replace(false) {
            NSApplication::sharedApplication(mtm()).unhide(None);
        }
        self.layout();
    }

    fn tick(&self) {
        let (revision, status, progress) = { let s = self.shared.lock().unwrap(); (s.revision, s.status.clone(), s.progress.clone()) };
        let stale = revision != self.revision.replace(revision);
        // Waits its turn, so it can't close a question or take a click meant for a new instance.
        if self.alert.borrow().is_none() && self.open.borrow().as_ref().map(|o| o.kind) != Some(Panel::New) && let Some((title, message)) = jobs::next_boosted(&self.shared) {
            self.alert_rows(&title, &message, (300., 100.), vec![vec![AlertButton { text: "OK", color: amber(), weight: semibold(), act: Box::new(|| {}) }]], || {});
        }
        if self.rebuild.replace(false) || stale {
            let ask = self.shared.lock().unwrap().java_ask.clone();
            if self.java_asked.replace(ask.is_some()) != ask.is_some() {
                match &ask { Some(j) => self.ask_for_java(j), None => self.close_alert() }
            }
            let plan = self.shared.lock().unwrap().folder_ask.clone();
            if self.folder_asked.replace(plan.is_some()) != plan.is_some() && let Some(p) = plan { self.ask_to_move(p); }
            self.refresh();
            let kind = self.open.borrow().as_ref().map(|o| o.kind);
            // A download starting or ending is no reason to interrupt someone typing.
            let typing = self.window.firstResponder().is_some_and(|r| r.downcast_ref::<NSText>().is_some());
            if kind == Some(Panel::Mods) { mods::refresh(); }
            else if kind == Some(Panel::New) { create::refresh(); }
            else if let Some(k) = kind && !(stale && typing) { self.replace_panel(k); }
        }
        create::progress();
        if matches!(status, Status::Installing | Status::Moving) {
            let moving = status == Status::Moving;
            let f = progress.fraction();
            let done = progress.total.load(Relaxed) > 0 && f >= 1.0;
            set_text(&self.play.title, &if done { "Finishing".into() } else if f > 0. { format!("{} {:.0}%", if moving { "Moving" } else { "Downloading" }, f * 100.) } else if moving { "Moving files".into() } else { "Checking files".to_string() });
            self.play_fill.setFrame(rect(0., 0., self.play.glass.frame().size.width * f, DOCK));
            self.place_play();
        }
        if self.window.occlusionState().contains(NSWindowOcclusionState::Visible) || self.last_pose.get().0 == i32::MAX {
            self.draw_player();
        }
        let dead = self.eggs.get().died(Instant::now()).is_some();
        if dead != self.death.borrow().is_some() { if dead { self.show_death(); } else if let Some(v) = self.death.take() { v.removeFromSuperview(); } }
    }
    /// The centred iOS alert, with a cancel button and one other.
    pub fn alert(&self, title: &str, message: &str, verb: &str, action: impl Fn() + 'static) {
        self.alert_rows(title, message, (270., 36.), vec![vec![
            AlertButton { text: "Cancel", color: amber(), weight: semibold(), act: Box::new(|| {}) },
            AlertButton { text: verb, color: red(), weight: regular(), act: Box::new(action) },
        ]], || {});
    }
    /// An alert that only needs reading.
    pub fn notice(&self, title: &str, message: &str) {
        self.alert_rows(title, message, (270., 52.), vec![vec![AlertButton { text: "OK", color: amber(), weight: semibold(), act: Box::new(|| {}) }]], || {});
    }
    /// An iOS menu next to `anchor`: a title, a symbol and an action per row. Clicking outside closes it.
    pub fn menu(&self, anchor: &NSView, items: Vec<(&str, &str, Box<dyn Fn()>)>) {
        self.close_alert();
        let b = self.root.bounds().size;
        let a = anchor.convertRect_toView(anchor.bounds(), Some(&self.root));
        let cover = flipped(rect(0., 0., b.width, b.height));
        cover.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        press(&cover, "Close menu", || app().close_alert());
        let (w, h) = (220., items.len() as f64 * 44.);
        let below = a.origin.y + a.size.height + 2.;
        let y = if below + h > b.height - 12. { a.origin.y - h - 2. } else { below };
        let (v, c) = frosted(rect(a.origin.x.min(b.width - w - 12.), y, w, h), 13.);
        fill(&c, &rgba(0.15, 0.15, 0.16, 0.75), 0.);
        for (i, (text, symbol, act)) in items.into_iter().enumerate() {
            let r = flipped(rect(0., i as f64 * 44., w, 44.));
            label(&r, rect(16., 12., w - 60., 20.), text, &font(15., regular()), &rgba(1., 1., 1., 1.));
            icon(&r, rect(w - 40., 10., 24., 24.), symbol, 15., &rgba(1., 1., 1., 0.9));
            press(&r, text, move || { app().close_alert(); act(); });
            c.addSubview(&r);
            if i > 0 { hairline(&c, 0., i as f64 * 44., w); }
        }
        cover.addSubview(&v);
        cover.setAlphaValue(0.);
        self.root.addSubview(&cover);
        animate(0.15, || cover.animator_alpha(1.));
        *self.alert.borrow_mut() = Some(cover);
    }
    /// Lists the speed mods with a box to tick for each. `verb` can't be pressed while none is ticked.
    pub fn pick_mods(&self, title: &str, message: &str, verb: &str, picks: Picks, done: impl Fn(Picks) + 'static) {
        const ROW: f64 = 42.;
        let now = Rc::new(Cell::new(picks));
        let chosen = now.clone();
        let (c, buttons) = self.alert_rows(title, message, (320., 60. + ROW * boost::MODS.len() as f64), vec![vec![
            AlertButton { text: "Cancel", color: amber(), weight: regular(), act: Box::new(|| {}) },
            AlertButton { text: verb, color: amber(), weight: semibold(), act: Box::new(move || done(chosen.get())) },
        ]], || {});
        let Some((main, main_press)) = buttons.into_iter().nth(1) else { return };
        for (n, (_, name, about)) in boost::MODS.into_iter().enumerate() {
            let r = flipped(rect(8., 104. + n as f64 * ROW, 304., ROW));
            let tick = flipped(rect(8., 10., 22., 22.));
            let mark = icon(&tick, rect(0., 0., 22., 22.), "checkmark", 12., &ink());
            r.addSubview(&tick);
            label(&r, rect(42., 3., 250., 18.), name, &font(14., medium()), &rgba(1., 1., 1., 1.));
            label(&r, rect(42., 21., 254., 16.), about, &font(12., regular()), &rgba(1., 1., 1., 0.65));
            let me = Rc::new(RefCell::new(objc2::rc::Weak::<Press>::default()));
            let (now, main, main_press, b) = (now.clone(), main.clone(), main_press.clone(), me.clone());
            let flip = now.clone();
            let show = move || {
                let on = now.get()[n];
                fill(&tick, &*if on { amber() } else { rgba(1., 1., 1., 0.16) }, 6.);
                mark.setHidden(!on);
                if let Some(p) = b.borrow().load() { announce(&p, unsafe { NSAccessibilityCheckBoxRole }, on); }
                main_press.setEnabled(boost::any(now.get()));
                main.setAlphaValue(if boost::any(now.get()) { 1. } else { 0.35 });
            };
            show();
            let p = press(&r, name, move || { let mut v = flip.get(); v[n] = !v[n]; flip.set(v); show(); });
            announce(&p, unsafe { NSAccessibilityCheckBoxRole }, picks[n]);
            *me.borrow_mut() = objc2::rc::Weak::from_retained(&p);
            c.addSubview(&r);
        }
    }
    /// Asks which speed mods to add before anything is downloaded.
    pub fn ask_boost(&self, i: Instance) {
        self.pick_mods("Add speed mods?", &boost::question(Some(&i.name), i.loader), "Add", boost::picks(&i), move |p| jobs::boost(&app().shared, i.clone(), p));
    }
    /// Asks before a Java download. The install thread is waiting for the answer.
    /// Game files in Settings: where they are, and what can be done about it.
    pub fn game_files(&self) {
        let button = |text, weight, act: Box<dyn Fn()>| vec![AlertButton { text, color: amber(), weight, act }];
        let mut rows = vec![button("Choose Another Folder", semibold(), Box::new(|| {
            let panel = NSOpenPanel::openPanel(mtm());
            panel.setCanChooseFiles(false);
            panel.setCanChooseDirectories(true);
            panel.setCanCreateDirectories(true);
            panel.setMessage(Some(&NSString::from_str("Choose a folder for Minecraft, worlds, mods and Java")));
            if panel.runModal() != NSModalResponseOK { return; }
            if let Some(p) = panel.URLs().iter().next().and_then(|u| u.path()) { jobs::plan_folder(&app().shared, Some(p.to_string().into())); }
        }))];
        if paths::chosen().is_some() { rows.push(button("Use the Usual Folder", regular(), Box::new(|| jobs::plan_folder(&app().shared, None)))); }
        rows.push(button("Cancel", regular(), Box::new(|| {})));
        self.alert_rows("Game files", &folder::about(), (330., 72.), rows, || {});
    }
    fn ask_to_move(&self, p: folder::Plan) {
        let (title, message) = p.question();
        let drop_it = || jobs::update(&app().shared, |s| s.folder_ask = None);
        let button = |text, weight, act: Box<dyn Fn()>| vec![AlertButton { text, color: amber(), weight, act }];
        let go = |stay: bool| -> Box<dyn Fn()> { let p = p.clone(); Box::new(move || { app().show(None); jobs::change_folder(&app().shared, p.clone(), stay) }) };
        let rows = if p.found { vec![button("Use This Folder", semibold(), go(true)), button("Cancel", regular(), Box::new(drop_it))] }
            else { vec![button("Move Files", semibold(), go(false)), button("Start Empty There", regular(), go(true)), button("Cancel", regular(), Box::new(drop_it))] };
        self.alert_rows(title, &message, (330., 72.), rows, drop_it);
    }
    fn ask_for_java(&self, j: &jobs::JavaAsk) {
        let answer = |yes: bool| jobs::update(&app().shared, |s| s.java_answer = Some(yes));
        self.alert_rows(
            &format!("Install Java {}?", j.major),
            &format!("Minecraft {} needs it. The download from Mojang is {} MB.", j.version, j.mb),
            (320., 36.),
            vec![vec![AlertButton { text: "Install", color: amber(), weight: semibold(), act: Box::new(move || answer(true)) }],
            vec![AlertButton { text: "Don't ask again (install automatically)", color: amber(), weight: regular(), act: Box::new(move || {
                    app().cfg.borrow_mut().auto_java = true;
                    app().save();
                    answer(true);
                }) }],
            vec![AlertButton { text: "Cancel", color: amber(), weight: regular(), act: Box::new(move || answer(false)) }]],
            move || answer(false),
        );
    }
    /// Gives back the box and its buttons. Every button closes the alert. Clicking outside it closes it too, after `dismissed`.
    fn alert_rows(&self, title: &str, message: &str, (w, message_height): (f64, f64), rows: Vec<Vec<AlertButton>>, dismissed: impl Fn() + 'static) -> (Retained<Flipped>, Vec<(Retained<Flipped>, Retained<Press>)>) {
        self.close_alert();
        let b = self.root.bounds().size;
        let dim = flipped(rect(0., 0., b.width, b.height));
        fill(&dim, &rgba(0., 0., 0., 0.35), 0.);
        dim.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        press(&dim, "Cancel", move || { dismissed(); app().close_alert(); });
        let top = 56. + message_height;
        let h = top + rows.len() as f64 * 44.;
        let (v, c) = frosted(rect(((b.width - w) / 2.).round(), ((b.height - h) / 2.).round(), w, h), 14.);
        v.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin | NSAutoresizingMaskOptions::ViewMaxXMargin
            | NSAutoresizingMaskOptions::ViewMinYMargin | NSAutoresizingMaskOptions::ViewMaxYMargin);
        fill(&c, &rgba(0.15, 0.15, 0.16, 0.75), 0.);
        // Swallows clicks, so only the dimmed area behind closes the alert.
        press(&c, title, || {});
        label(&c, rect(16., 19., w - 32., 22.), title, &font(16., semibold()), &rgba(1., 1., 1., 1.)).setAlignment(NSTextAlignment::Center);
        paragraph(&c, rect(16., 44., w - 32., message_height), message, 13., &rgba(1., 1., 1., 0.9)).setAlignment(NSTextAlignment::Center);
        let mut buttons = vec![];
        for (i, row) in rows.into_iter().enumerate() {
            let (y, bw) = (top + i as f64 * 44., w / row.len() as f64);
            hairline(&c, 0., y, w);
            for (n, b) in row.into_iter().enumerate() {
                let r = flipped(rect(n as f64 * bw, y, bw, 44.));
                label(&r, rect(0., 11., bw, 22.), b.text, &font(16., b.weight), &b.color).setAlignment(NSTextAlignment::Center);
                let act = b.act;
                let p = press(&r, b.text, move || { act(); app().close_alert(); });
                c.addSubview(&r);
                buttons.push((r.clone(), p));
                if n > 0 {
                    let line = flipped(rect(n as f64 * bw, y, 0.5, 44.));
                    fill(&line, &rgba(1., 1., 1., 0.14), 0.);
                    c.addSubview(&line);
                }
            }
        }
        dim.addSubview(&v);
        dim.setAlphaValue(0.);
        self.root.addSubview(&dim);
        animate(0.2, || dim.animator_alpha(1.));
        *self.alert.borrow_mut() = Some(dim);
        (c, buttons)
    }
    /// Closes what is in front. Gives whether there was anything.
    fn escape(&self) -> bool {
        if self.eggs.get().died(Instant::now()).is_some() { self.egg(|e| e.respawn(Instant::now())); return true; }
        if self.alert.borrow().is_some() { self.cancel_alert(); return true; }
        let open = self.open.borrow().is_some();
        if open { self.show(None); }
        open
    }
    /// The install thread waits for an answer about Java, so it gets a no.
    fn cancel_alert(&self) {
        if self.shared.lock().unwrap().java_ask.is_some() { jobs::update(&self.shared, |s| s.java_answer = Some(false)); }
        self.close_alert();
    }
    pub fn close_alert(&self) {
        if let Some(v) = self.alert.take() { let gone = v.clone(); animate_then(0.15, move || v.animator_alpha(0.), move || gone.removeFromSuperview()); }
    }
    fn replace_panel(&self, k: Panel) {
        let o = panels::build(k);
        o.view.setFrame(self.panel_frame(k, o.view.frame().size));
        // An open alert or the death screen stays in front of the fresh panel.
        let front: Option<Retained<Flipped>> = self.alert.borrow().clone().or(self.death.borrow().clone());
        match front {
            Some(f) => self.root.addSubview_positioned_relativeTo(&o.view, NSWindowOrderingMode::Below, Some(&f)),
            None => self.root.addSubview(&o.view),
        }
        if let Some(old) = self.open.replace(Some(o)) { old.view.removeFromSuperview(); }
    }

    fn egg<T>(&self, f: impl FnOnce(&mut Eggs) -> T) -> T {
        let mut e = self.eggs.get();
        let out = f(&mut e);
        self.eggs.set(e);
        out
    }
    /// Listens for the Konami code while nothing else wants the keyboard.
    fn listen_for_code() {
        let block = RcBlock::new(|e: std::ptr::NonNull<NSEvent>| -> *mut NSEvent {
            let a = app();
            let event = unsafe { e.as_ref() };
            let typing = a.window.firstResponder().is_some_and(|r| r.downcast_ref::<NSText>().is_some());
            // With no text field in use, macOS doesn't pass Escape on to the views.
            if event.keyCode() == 53 && !typing && a.escape() { return std::ptr::null_mut(); }
            let busy = typing || a.open.borrow().is_some() || a.alert.borrow().is_some() || reduce_motion();
            // Key positions, so it also works with a Thai or other keyboard layout.
            let key = match event.keyCode() { 126 => Some(Key::Up), 125 => Some(Key::Down), 123 => Some(Key::Left), 124 => Some(Key::Right), 11 => Some(Key::B), 0 => Some(Key::A), _ => None };
            // Keys of the code go no further, or macOS would beep at each one.
            if !busy && a.egg(|g| g.key(key, Instant::now())) { std::ptr::null_mut() } else { e.as_ptr() }
        });
        // The listener stays for as long as the app runs.
        std::mem::forget(unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &block) });
    }
    /// Minecraft's death screen, over everything until they respawn.
    fn show_death(&self) {
        self.show(None);
        let b = self.root.bounds().size;
        let v = flipped(rect(0., 0., b.width, b.height));
        v.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        fill(&v, &rgba(0.36, 0.02, 0.02, 0.62), 0.);
        // Keeps clicks off the buttons underneath.
        press(&v, "You Died!", || {});
        let c = flipped(rect((b.width - 440.) / 2., (b.height - 250.) / 2., 440., 250.));
        c.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin | NSAutoresizingMaskOptions::ViewMaxXMargin
            | NSAutoresizingMaskOptions::ViewMinYMargin | NSAutoresizingMaskOptions::ViewMaxYMargin);
        let white = rgba(1., 1., 1., 1.);
        let name = self.cfg.borrow().account().map_or("Player".to_string(), |a| a.name.clone());
        for (y, h, text, size, color) in [
            (0., 72., "You Died!".to_string(), 56., &white),
            (84., 24., format!("{name} puked too much"), 17., &white),
            (114., 24., format!("Pukes: {}", eggs::DEADLY), 17., &rgba(1., 1., 0.33, 1.)),
        ] {
            // A hard shadow down and to the right, like Minecraft's lettering.
            let d = if size > 40. { 4. } else { 1.5 };
            label(&c, rect(d, y + d, 440., h), &text, &font(size, bold()), &rgba(0.14, 0.12, 0.05, 0.9)).setAlignment(NSTextAlignment::Center);
            label(&c, rect(0., y, 440., h), &text, &font(size, bold()), color).setAlignment(NSTextAlignment::Center);
        }
        let button = flipped(rect(60., 170., 320., 44.));
        fill(&button, &rgba(0., 0., 0., 1.), 0.);
        // Light along the top and left, dark along the bottom, as on Minecraft's stone buttons.
        for (r, k) in [(rect(2., 2., 316., 40.), 0.68), (rect(4., 4., 314., 38.), 0.30), (rect(4., 4., 312., 34.), 0.44)] {
            let part = flipped(r);
            fill(&part, &rgba(k, k, k, 1.), 0.);
            button.addSubview(&part);
        }
        for (d, color) in [(1.5, rgba(0.16, 0.16, 0.16, 1.)), (0., white.clone())] {
            label(&button, rect(d, 10. + d, 320., 22.), "Respawn", &font(16., bold()), &color).setAlignment(NSTextAlignment::Center);
        }
        press(&button, "Respawn", || app().egg(|e| e.respawn(Instant::now())));
        c.addSubview(&button);
        v.addSubview(&c);
        v.setAlphaValue(0.);
        self.root.addSubview(&v);
        animate(0.5, || v.animator_alpha(1.));
        *self.death.borrow_mut() = Some(v);
    }
    fn draw_player(&self) {
        let still = reduce_motion();
        let (mut l, to) = (self.look.get(), if still { (0., 0.) } else { self.look_at.get() });
        l = (l.0 + (to.0 - l.0) * 0.16, l.1 + (to.1 - l.1) * 0.16);
        self.look.set(l);
        let time = if still { 0. } else { self.started.elapsed().as_secs_f32() };
        if self.eggs.get().dizzy() { self.yaw.set(skin::towards_front(self.yaw.get())); }
        let yaw = self.yaw.get();
        let look = self.egg(|e| e.look(Instant::now()));
        self.player.setHidden(look.is_some_and(|l| l.empty()));
        if self.player.isHidden() { return; }
        let pose = Pose { time, yaw, head_yaw: (l.0 - yaw * 0.55).clamp(-1.0, 1.0), head_pitch: l.1.clamp(-0.5, 0.5), look: look.unwrap_or_default(), sparkles: !still && self.cfg.borrow().looks().sparkles, snow: !still && self.cfg.borrow().looks().snow };
        let k = |v: f32| (v * 400.) as i32;
        let rough = (k(yaw), k(pose.head_yaw), k(pose.head_pitch), (time * 15.) as i32);
        let usual = self.player_frame.get();
        let frame = if look.is_some() { self.root.bounds() } else { usual };
        if self.last_pose.replace(rough) == rough && look.is_none() && self.player.frame() == frame { return; }
        let s = frame.size;
        // A very large window gets a softer explosion instead of a slow one.
        let scale = self.window.backingScaleFactor().min((4e6 / (s.width * s.height)).sqrt());
        let (w, h) = ((s.width * scale) as usize, (s.height * scale) as usize);
        if w == 0 || h == 0 { return; }
        let stand = Stand {
            x: ((usual.origin.x + usual.size.width / 2. - frame.origin.x) * scale) as f32,
            feet: ((usual.origin.y + usual.size.height * skin::FEET as f64 - frame.origin.y) * scale) as f32,
            height: (usual.size.height * scale) as f32,
        };
        let px = self.skin.borrow().render_at(w, h, stand, pose);
        self.player.setFrame(frame);
        if let (Some(layer), Some(img)) = (self.player.layer(), image(&px, w, h)) { show(&layer, &img); }
    }
}

/// Prints startup steps when `GLINT_TIMING` is set.
fn mark(step: &str) {
    if std::env::var_os("GLINT_TIMING").is_some() {
        println!("{:4.0} ms  {step}", crate::START.get().unwrap().elapsed().as_secs_f64() * 1000.);
    }
}
pub fn skin_for(a: Option<&Account>) -> Skin {
    a.and_then(|a| Skin::load(&auth::skin_path(&a.uuid))).unwrap_or_else(|| Skin::generated(a.map_or("Glint", |a| &a.name)))
}
pub fn file_url(p: &std::path::Path) -> Retained<NSURL> { NSURL::fileURLWithPath(&NSString::from_str(&p.to_string_lossy())) }
