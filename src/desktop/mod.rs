//! The Linux and Windows window. It has the same layout and wording as the Mac one, drawn with egui.
mod draw;
mod login;
mod sheets;
mod supporter;
mod system;

use crate::{access, core::{auth, boost, ely, config::{Account, Config, Instance, Kind, Loader}, folder, install, meta::Catalog, mods::{self, Local, Manual}, paths, supporter as thanks}, jobs::{self, Login, Pack, Results, Shared, Status}, eggs::{self, Eggs}, skin::{self, Pose, Skin, Stand}};
use draw::*;
pub use system::{open_with_desktop, trash};
use system::system_fonts;
use eframe::egui::{self, epaint::text::{HintingTarget, SmoothHinting}, Align, Color32, ColorImage, FontData, FontDefinitions, FontFamily, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, pos2, vec2};
use std::{collections::{HashMap, HashSet}, path::PathBuf, sync::{Arc, atomic::Ordering::Relaxed, mpsc::{Receiver, Sender, channel}}, time::{Duration, Instant}};

pub const DOCK: f32 = 56.;
const INTER: [(Weight, &[u8]); 4] = [
    (Weight::Regular, include_bytes!("../../assets/inter/Inter-Regular.ttf")), (Weight::Medium, include_bytes!("../../assets/inter/Inter-Medium.ttf")),
    (Weight::Semibold, include_bytes!("../../assets/inter/Inter-SemiBold.ttf")), (Weight::Bold, include_bytes!("../../assets/inter/Inter-Bold.ttf")),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Panel { Instances, New, Accounts, Settings, Access, Mods, Microsoft, Ely, Supporter, Player }

/// A question in the middle of the window, or something to read.
pub enum Alert { DeleteInstance(Instance), RemoveAccount(Account), RemoveMod(Local), Notice(String, String),
    /// The list of speed mods: for an instance, or for the one being made.
    Boost(Option<Instance>, boost::Picks),
    /// Where the game files are, and what can be done about it.
    GameFiles,
    /// A skin to send to Minecraft, and whether its arms are slim.
    Skin(Account, Vec<u8>, bool) }

/// Answers from the desktop's file chooser, which runs on its own thread.
pub enum Picked { Mods(Instance, bool, Vec<PathBuf>), Pack(PathBuf), Fonts(FontDefinitions), Skin(Option<Account>, PathBuf), Folder(PathBuf) }

/// What the window needs from disk, read again only when something changed.
#[derive(Default)]
pub struct Seen {
    pub installed: bool,
    /// Whether Boost FPS is on for this instance, and whether it is adding mods now.
    pub boost: bool,
    pub boosting: bool,
    pub local: Vec<Local>,
    pub missing: Vec<Manual>,
    pub have: HashSet<String>,
}

pub struct Glint {
    pub cfg: Config,
    pub shared: Shared,
    pub open: Option<Panel>,
    pub alert: Option<Alert>,
    /// Where the open ••• menu is, and its instance. Without one it's the menu next to the account.
    pub menu: Option<(Pos2, Option<Instance>)>,
    pub seen: Seen,
    pub catalog: Option<Catalog>,
    pub catalog_error: Option<String>,
    pub login: Login,
    typed: login::Typed,
    pub pack: Pack,
    pub results: Results,
    pub status: Status,
    pub form: sheets::Form,
    pub icons: HashMap<PathBuf, Option<TextureHandle>>,
    pub faces: HashMap<String, TextureHandle>,
    pub picked: (Sender<Picked>, Receiver<Picked>),
    pub stale: bool,
    revision: u64,
    dismissed: Option<Status>,
    skin: Skin,
    skin_of: Option<Account>,
    shelf: supporter::Shelf,
    scene: usize,
    skins_seen: u64,
    backdrop: TextureHandle,
    frost: TextureHandle,
    player: Option<TextureHandle>,
    pose: (i32, i32, i32, i32, usize, usize),
    yaw: f32,
    eggs: Eggs,
    look: (f32, f32),
    look_at: (f32, f32),
    started: Instant,
    minimized: bool,
}

pub fn run() {
    let icon = image::load_from_memory(include_bytes!("../../assets/glint.png")).unwrap().into_rgba8();
    let icon = egui::IconData { width: icon.width(), height: icon.height(), rgba: icon.into_raw() };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Glint").with_app_id("app.glint.launcher").with_icon(icon)
            .with_inner_size([1040., 660.]).with_min_inner_size([860., 620.]),
        centered: true,
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("Glint", options, Box::new(|cc| Ok(Box::new(Glint::new(&cc.egui_ctx))))) {
        eprintln!("Couldn't open the window: {e}");
        std::process::exit(1);
    }
}

/// How much larger to draw things in a window of this size: 1 up to 2, in quarters.
fn zoom_for(window: egui::Vec2) -> f32 {
    let room = (window.x / 1040.).min(window.y / 660.);
    ((room * 0.85 * 4.).floor() / 4.).clamp(1., 2.)
}
fn fonts(extra: Vec<(String, FontData)>) -> FontDefinitions {
    let mut f = FontDefinitions::empty();
    let names: Vec<String> = extra.iter().map(|(n, _)| n.clone()).collect();
    for (n, d) in extra { f.font_data.insert(n, Arc::new(d)); }
    for (w, bytes) in INTER {
        let FontFamily::Name(name) = w.family() else { unreachable!() };
        f.font_data.insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
        let list: Vec<String> = std::iter::once(name.to_string()).chain(names.clone()).collect();
        f.families.insert(w.family(), list.clone());
        if &*name == "regular" { f.families.insert(FontFamily::Proportional, list.clone()); f.families.insert(FontFamily::Monospace, list); }
    }
    for (name, v) in [("fill", egui_phosphor::Variant::Fill), ("strong", egui_phosphor::Variant::Bold)] {
        f.font_data.insert(name.into(), Arc::new(FontData::from_static(v.font_bytes())));
        f.families.insert(FontFamily::Name(name.into()), vec![name.into()]);
    }
    // Fits upright strokes to whole pixels, which keeps small text crisp on a 1080p screen.
    for d in f.font_data.values_mut() {
        Arc::make_mut(d).tweak.hinting_target = HintingTarget::Smooth(SmoothHinting { preserve_linear_metrics: false, ..Default::default() });
    }
    f
}
impl Glint {
    fn new(ctx: &egui::Context) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        ctx.set_fonts(fonts(vec![]));
        ctx.all_styles_mut(|s| {
            s.visuals.selection.bg_fill = AMBER.gamma_multiply(0.45);
            s.visuals.text_cursor.stroke.color = AMBER;
            s.interaction.selectable_labels = false;
            s.spacing.item_spacing = vec2(0., 0.);
            s.spacing.scroll = egui::style::ScrollStyle::floating();
        });
        let cfg = Config::load();
        let scene = thanks::scene(cfg.looks().scene);
        let (backdrop, frost) = supporter::scenery(ctx, scene);
        access::choose(cfg.calm, cfg.contrast);
        std::thread::spawn(access::ask_system);
        let shared = Shared::default();
        jobs::check_folder(&shared);
        jobs::load_catalog(&shared);
        if let Some(i) = cfg.instance(None) { jobs::warm_up(i); }
        let picked = channel();
        let (tx, waker) = (picked.0.clone(), ctx.clone());
        std::thread::spawn(move || {
            let extra = system_fonts();
            if !extra.is_empty() && tx.send(Picked::Fonts(fonts(extra))).is_ok() { waker.request_repaint(); }
        });
        Self {
            cfg, shared, open: None, typed: Default::default(), alert: None, menu: None, seen: Seen::default(), catalog: None, catalog_error: None,
            login: Login::None, pack: Pack::None, results: Results::Loading, status: Status::Idle,
            form: Default::default(), icons: HashMap::new(), faces: HashMap::new(), picked, stale: true, revision: u64::MAX, dismissed: None,
            skin: Skin::generated("Glint"), skin_of: None, shelf: Default::default(), scene, skins_seen: 0, backdrop, frost, player: None, pose: Default::default(),
            yaw: skin::FRONT, eggs: Eggs::default(), look: (0., 0.), look_at: (0., 0.), started: Instant::now(), minimized: false,
        }
    }

    pub fn save(&self) { if let Err(e) = self.cfg.save() { eprintln!("{e}"); } }
    pub fn changed(&mut self) { self.save(); self.stale = true; }
    pub fn instance(&self) -> Option<Instance> {
        self.cfg.instance(self.catalog.as_ref().map(|c| c.manifest.latest.release.as_str()))
    }
    /// Writes the automatic first instance down, so later releases don't change it.
    pub fn settle(&mut self) {
        if self.cfg.instances.is_empty() && let Some(i) = self.instance() { self.cfg.add_instance(i); self.changed(); }
    }
    pub fn fail(&mut self, text: &str) {
        jobs::update(&self.shared, |s| if !s.status.busy() { s.status = Status::Failed(text.into()) });
        self.dismissed = None;
    }
    pub fn show(&mut self, p: Option<Panel>) {
        self.menu = None;
        if matches!(self.open, Some(Panel::Microsoft | Panel::Ely)) { self.login_closed(); }
        if self.open == Some(Panel::Supporter) { self.supporter_closed(); }
        self.open = p;
        if p.is_some() { self.settle(); }
        match p {
            Some(Panel::Mods) => { self.form.notice = None; self.search_mods(); }
            Some(Panel::New) => self.form.start(&self.shared),
            Some(Panel::Microsoft) => self.start_microsoft(),
            _ => {}
        }
    }
    fn toggle_panel(&mut self, p: Panel) { self.show(if self.open == Some(p) { None } else { Some(p) }); }
    pub fn search_mods(&self) {
        if let Some(i) = self.instance() && i.loader != Loader::None { jobs::search_mods(&self.shared, jobs::Find::Mods(i), self.form.mod_search.clone()); }
    }

    /// Asks the desktop for files without holding up the window.
    pub fn pick_mods(&self, ctx: &egui::Context, i: Instance, from_menu: bool) {
        let (tx, ctx) = (self.picked.0.clone(), ctx.clone());
        std::thread::spawn(move || {
            let title = format!("Choose {} mods to add to {}", i.loader.name(), i.name);
            if let Some(files) = rfd::FileDialog::new().set_title(title).add_filter("Mods", &["jar"]).pick_files() && !files.is_empty() {
                let _ = tx.send(Picked::Mods(i, from_menu, files));
                ctx.request_repaint();
            }
        });
    }
    fn pick_folder(&self, ctx: &egui::Context) {
        let (tx, ctx) = (self.picked.0.clone(), ctx.clone());
        std::thread::spawn(move || {
            if let Some(f) = rfd::FileDialog::new().set_title("Choose a folder for Minecraft, worlds, mods and Java").pick_folder() {
                let _ = tx.send(Picked::Folder(f));
                ctx.request_repaint();
            }
        });
    }
    pub fn pick_pack(&self, ctx: &egui::Context) {
        let (tx, ctx) = (self.picked.0.clone(), ctx.clone());
        std::thread::spawn(move || {
            if let Some(f) = rfd::FileDialog::new().set_title("Choose a Modrinth pack (.mrpack)").add_filter("Modrinth pack", &["mrpack"]).pick_file() {
                let _ = tx.send(Picked::Pack(f));
                ctx.request_repaint();
            }
        });
    }
    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(p) = self.picked.1.try_recv() {
            match p {
                Picked::Fonts(f) => ctx.set_fonts(f),
                Picked::Folder(f) => jobs::plan_folder(&self.shared, Some(f)),
                Picked::Skin(a, f) => self.use_skin(a, f),
                Picked::Pack(f) => jobs::install_pack(&self.shared, jobs::PackFrom::File(f)),
                Picked::Mods(i, from_menu, files) => {
                    let (mut added, mut problem) = (0, None);
                    for f in files { match mods::add_file(&f, &i) { Ok(()) => added += 1, Err(e) => problem = Some(e) } }
                    self.stale = true;
                    if from_menu {
                        let title = match added { 0 => "No mods added".into(), 1 => "1 mod added".into(), n => format!("{n} mods added") };
                        self.alert = Some(Alert::Notice(title, problem.unwrap_or(format!("Added to {}.", i.name))));
                    } else {
                        self.form.notice = problem;
                        self.form.mod_tab = 1;
                    }
                }
            }
        }
    }

    /// Brings the window's copies in line with the running jobs and the files on disk.
    fn refresh(&mut self) {
        let fresh = {
            let s = self.shared.lock().unwrap();
            let fresh = s.revision != self.revision;
            if fresh {
                self.revision = s.revision;
                (self.status, self.login, self.pack, self.results) = (s.status.clone(), s.login.clone(), s.pack.clone(), s.mods.results.clone());
                (self.catalog, self.catalog_error) = (s.catalog.clone(), s.catalog_error.clone());
                if s.skin_changes != self.skins_seen { self.skins_seen = s.skin_changes; self.faces.clear(); self.player = None; }
            }
            fresh
        };
        if !fresh && !self.stale { return; }
        self.stale = false;
        self.icons.retain(|_, t| t.is_some());
        if let Login::Done(a) = self.login.clone() {
            jobs::cancel_sign_in(&self.shared);
            self.faces.clear();
            self.skin_of = None;
            self.cfg.add(a);
            self.save();
            if matches!(self.open, Some(Panel::Microsoft | Panel::Ely)) { self.show(None); }
        }
        if let Pack::Done(i) = self.pack.clone() {
            jobs::update(&self.shared, |s| s.pack = Pack::None);
            self.pack = Pack::None;
            self.finish(i);
            self.stale = false;
        }
        let account = self.cfg.account().cloned();
        if self.skin_of != account || self.player.is_none() {
            let own = self.cfg.looks().own_skin.then(|| Skin::load(&thanks::own_skin())).flatten();
            self.skin = own.unwrap_or_else(|| skin_for(account.as_ref()));
            self.skin_of = account;
            self.pose = Default::default();
        }
        let inst = self.instance();
        self.seen.installed = inst.as_ref().is_some_and(install::is_installed);
        self.seen.boost = inst.as_ref().is_some_and(boost::is_on);
        self.seen.boosting = inst.as_ref().is_some_and(|i| jobs::is_boosting(&self.shared, i));
        if self.open == Some(Panel::Mods) && let Some(i) = &inst {
            (self.seen.local, self.seen.missing, self.seen.have) = (mods::local(i), mods::missing(i), mods::installed_keys(i));
        }
    }
    pub fn finish(&mut self, i: Instance) {
        if let Err(e) = std::fs::create_dir_all(i.dir()) { return self.fail(&format!("Couldn't create the instance: {e}")); }
        self.settle();
        self.cfg.add_instance(i);
        self.changed();
        self.show(None);
    }

    fn press_play(&mut self) {
        if matches!(self.status, Status::Installing | Status::Moving) { return jobs::cancel_install(&self.shared); }
        if self.status.busy() { return; }
        let Some(account) = self.cfg.account().cloned() else { return self.show(Some(Panel::Accounts)) };
        let Some(inst) = self.instance() else { return jobs::load_catalog(&self.shared) };
        // A mod can arrive before one it needs, so starting halfway could crash the game.
        if jobs::is_boosting(&self.shared, &inst) {
            self.alert = Some(Alert::Notice("Adding speed mods".into(), "Wait a few seconds, then press Play.".into()));
            return;
        }
        self.show(None);
        self.settle();
        self.dismissed = None;
        jobs::play(&self.shared, self.cfg.clone(), account, inst);
    }

    // ---- Drawing

    /// The part of the backdrop picture that lies behind `r`, for a picture that fills `all`.
    fn behind(all: Rect, r: Rect) -> Rect {
        let k = (all.width() / 1.6).max(all.height());
        let picture = Rect::from_center_size(all.center(), vec2(k * 1.6, k));
        let map = |p: Pos2| pos2((p.x - picture.left()) / picture.width(), (p.y - picture.top()) / picture.height());
        Rect::from_min_max(map(r.min), map(r.max))
    }
    /// Frosted glass from iOS 16 to 18: the blurred backdrop under a dark tint.
    pub fn frosted(&self, ui: &Ui, r: Rect, radius: u8, tint: f32) {
        let all = ui.ctx().content_rect();
        let p = ui.painter();
        p.add(egui::Shadow { offset: [0, 6], blur: 26, spread: 0, color: black(0.28) }.as_shape(r, radius));
        p.add(egui::epaint::RectShape::filled(r, radius, Color32::WHITE).with_texture(self.frost.id(), Self::behind(all, r)));
        let tint = if access::contrast() { 1. } else { tint };
        p.rect_filled(r, radius, Color32::from_rgba_unmultiplied(28, 28, 32, (tint * 255.) as u8));
        outline(ui, r, radius);
    }

    /// Minecraft's death screen, over everything until they respawn.
    fn death(&mut self, ui: &Ui, all: Rect, shown: f32) {
        // Keeps clicks off the buttons underneath.
        ui.interact(all, egui::Id::unique("death cover"), Sense::click_and_drag());
        let p = ui.painter();
        let ink = |c: Color32| c.gamma_multiply(shown);
        p.rect_filled(all, 0, ink(Color32::from_rgba_unmultiplied(92, 5, 5, 158)));
        let (x, y) = (all.center().x - 220., (all.center().y - 125.).round());
        let name = self.cfg.account().map_or("Player", |a| &a.name);
        for (dy, h, s, size, color) in [
            (0., 72., "You Died!".to_string(), 56., Color32::WHITE),
            (84., 24., format!("{name} puked too much"), 17., Color32::WHITE),
            (114., 24., format!("Pukes: {}", eggs::DEADLY), 17., Color32::from_rgb(255, 255, 84)),
        ] {
            // A hard shadow down and to the right, like Minecraft's lettering.
            let d = if size > 40. { 4. } else { 1.5 };
            text(ui, at(x + d, y + dy + d, 440., h), &s, Weight::Bold.size(size), ink(Color32::from_rgb(36, 30, 12)), Align::Center);
            text(ui, at(x, y + dy, 440., h), &s, Weight::Bold.size(size), ink(color), Align::Center);
        }
        let b = at((x + 60.).round(), y + 170., 320., 44.);
        let res = press(ui, b, "Respawn");
        // Light along the top and left, dark along the bottom, as on Minecraft's stone buttons.
        let grey = |k: u8| ink(Color32::from_gray(if res.hovered() { k.saturating_add(18) } else { k }));
        p.rect_filled(b, 0, ink(Color32::BLACK));
        for (r, k) in [(at(b.left() + 2., b.top() + 2., 316., 40.), 173), (at(b.left() + 4., b.top() + 4., 314., 38.), 77), (at(b.left() + 4., b.top() + 4., 312., 34.), 112)] { p.rect_filled(r, 0, grey(k)); }
        text(ui, b.translate(vec2(1.5, 1.5)), "Respawn", Weight::Bold.size(16.), ink(Color32::from_gray(40)), Align::Center);
        text(ui, b, "Respawn", Weight::Bold.size(16.), ink(Color32::WHITE), Align::Center);
        if res.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter)) { self.eggs.respawn(Instant::now()); }
    }
    fn player_frame(all: Rect) -> Rect {
        let feet = all.height() - 118.;
        let h = (feet - 164.) / (skin::FEET - 0.04);
        at(all.center().x - h * 0.36, feet - h * skin::FEET, h * 0.72, h)
    }
    fn draw_player(&mut self, ui: &Ui, all: Rect) {
        let usual = Self::player_frame(all);
        if self.eggs.dizzy() { self.yaw = skin::towards_front(self.yaw); }
        let look = self.eggs.look(Instant::now());
        if look.is_some_and(|l| l.empty()) { return; }
        // Flying blocks need the whole window.
        let r = if look.is_some() { all } else { usual };
        let l = &mut self.look;
        let still = access::calm();
        let to = if still { (0., 0.) } else { self.look_at };
        *l = (l.0 + (to.0 - l.0) * 0.16, l.1 + (to.1 - l.1) * 0.16);
        let time = if still { 0. } else { self.started.elapsed().as_secs_f32() };
        let pose = Pose { time, yaw: self.yaw, head_yaw: (l.0 - self.yaw * 0.55).clamp(-1., 1.), head_pitch: l.1.clamp(-0.5, 0.5), look: look.unwrap_or_default(), sparkles: !still && self.cfg.looks().sparkles, snow: !still && self.cfg.looks().snow };
        let k = |v: f32| (v * 400.) as i32;
        // A very large window gets a softer explosion instead of a slow one.
        let scale = ui.ctx().pixels_per_point().min((4e6 / (r.width() * r.height())).sqrt());
        let (w, h) = ((r.width() * scale) as usize, (r.height() * scale) as usize);
        let rough = (k(pose.yaw), k(pose.head_yaw), k(pose.head_pitch), (time * 15.) as i32, w, h);
        if (self.pose != rough || look.is_some()) && w > 0 && h > 0 {
            self.pose = rough;
            let stand = Stand { x: (usual.center().x - r.left()) * scale, feet: (usual.top() + usual.height() * skin::FEET - r.top()) * scale, height: usual.height() * scale };
            let img = ColorImage::from_rgba_premultiplied([w, h], &self.skin.render_at(w, h, stand, pose));
            match &mut self.player {
                Some(t) => t.set(img, TextureOptions::LINEAR),
                None => self.player = Some(ui.ctx().load_texture("player", img, TextureOptions::LINEAR)),
            }
        }
        if let Some(t) = &self.player { ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE); }
    }

    /// A dock button. Gives whether it was clicked.
    fn pill(&self, ui: &Ui, r: Rect, name: &str) -> egui::Response {
        self.frosted(ui, r, 17.min(r.height() as u8 / 2), 0.42);
        let res = press(ui, r, name);
        if res.is_pointer_button_down_on() { ui.painter().rect_filled(r, 17, white(0.1)); }
        res
    }

    fn home(&mut self, ui: &mut Ui, all: Rect) {
        let scene = thanks::scene(self.cfg.looks().scene);
        if scene != self.scene { self.scene = scene; (self.backdrop, self.frost) = supporter::scenery(ui.ctx(), scene); }
        let p = ui.painter().clone();
        p.image(self.backdrop.id(), all, Self::behind(all, all), Color32::WHITE);
        let mut shade = egui::Mesh::default();
        for (y, a) in [(0.55, 0.), (1., 0.55)] {
            for x in [all.left(), all.right()] { shade.colored_vertex(pos2(x, all.top() + all.height() * y), black(a)); }
        }
        shade.add_triangle(0, 1, 2);
        shade.add_triangle(1, 2, 3);
        p.add(shade);

        let back = ui.interact(all, egui::Id::unique("backdrop"), Sense::click_and_drag());
        if back.clicked() {
            self.show(None);
            // The canvas around the player is wider than they are.
            let f = Self::player_frame(all);
            let body = f.shrink2(vec2(f.width() * 0.18, 0.)).with_max_y(f.top() + f.height() * skin::FEET);
            if back.interact_pointer_pos().is_some_and(|p| body.contains(p)) && !access::calm() { self.eggs.click(Instant::now()); }
        }
        let by = back.drag_delta().x * 0.012;
        self.yaw += by;
        if !access::calm() { self.eggs.turn(by, Instant::now()); }
        if self.open.is_none() && !access::calm() && !ui.input(|i| i.pointer.any_down()) && let Some(p) = ui.ctx().pointer_latest_pos() {
            self.eggs.shake(p.x / all.width(), Instant::now());
        }
        if self.open.is_none() && self.alert.is_none() && !access::calm() && ui.ctx().memory(|m| m.focused().is_none()) {
            // Key positions, so it also works with a Thai or other keyboard layout.
            let keys: Vec<_> = ui.input(|i| i.events.iter().filter_map(|e| match e {
                egui::Event::Key { key, physical_key, pressed: true, repeat: false, .. } => Some(physical_key.unwrap_or(*key)),
                _ => None,
            }).collect());
            for k in keys {
                use egui::Key::*;
                let key = match k { ArrowUp => Some(eggs::Key::Up), ArrowDown => Some(eggs::Key::Down), ArrowLeft => Some(eggs::Key::Left), ArrowRight => Some(eggs::Key::Right), B => Some(eggs::Key::B), A => Some(eggs::Key::A), _ => None };
                self.eggs.key(key, Instant::now());
            }
        }
        self.look_at = ui.ctx().pointer_latest_pos().map_or((0., 0.), |p| ((p.x / all.width() - 0.5) * 1.5, (p.y / all.height() - 0.38) * 0.9));

        let inst = self.instance();
        if let Some(i) = &inst {
            let name = if i.name == i.version { "Minecraft" } else { &i.name };
            let line = if i.loader == Loader::None { name.to_string() } else { format!("{name} with {}", i.loader.name()) };
            text(ui, at(40., 48., all.width() - 80., 28.), &line, Weight::Semibold.size(20.), white(0.96), Align::Center);
            text(ui, at(0., 66., all.width(), 142.), &i.version, Weight::Semibold.size(if i.version.len() > 9 { 60. } else { 118. }), white(0.96), Align::Center);
        }
        self.draw_player(ui, all);

        let (vw, pw, gap) = (190., 210., 10.);
        let y = all.height() - 28. - DOCK;
        let x = ((all.width() - vw - pw - DOCK * 2. - gap * 3.) / 2.).round();
        let r = at(x, y, vw, DOCK);
        if self.pill(ui, r, "Choose instance").clicked() { self.toggle_panel(Panel::Instances); }
        text(ui, at(x + 22., y, vw - 66., DOCK), inst.as_ref().map_or("Loading versions", |i| &i.name), Weight::Semibold.size(15.), white(1.), Align::Min);
        icon(ui, pos2(x + vw - 28., y + DOCK / 2.), Icon::Up, 15., white(1.));

        self.play_button(ui, at(x + vw + gap, y, pw, DOCK));
        for (n, i, name, panel) in [(0., Icon::Puzzle, "Mods", Panel::Mods), (1., Icon::Gear, "Settings", Panel::Settings)] {
            let r = at(x + vw + pw + gap * 2. + n * (DOCK + gap), y, DOCK, DOCK);
            if self.pill(ui, r, name).clicked() { self.toggle_panel(panel); }
            icon(ui, r.center(), i, 20., white(1.));
        }

        let account = self.cfg.account().cloned();
        let name = account.as_ref().map_or("Add account", |a| a.name.as_str());
        let font = Weight::Semibold.size(14.);
        let nw = width(ui, name, font.clone()).min(200.) + 4.;
        let ours = self.cfg.is_supporter();
        let badge = if ours { 78. } else { 0. };
        let dots = at(all.width() - 56., 14., 40., 40.);
        if self.pill(ui, dots, "More").clicked() { self.show(None); self.menu = Some((pos2(dots.left(), dots.bottom() + 6.), None)); }
        icon(ui, dots.center(), Icon::Dots, 19., white(1.));
        let r = at(all.width() - 64. - nw - 56. - badge, 14., nw + 56. + badge, 40.);
        if self.pill(ui, r, "Accounts").clicked() { self.toggle_panel(Panel::Accounts); }
        match &account {
            Some(a) => self.face(ui, at(r.left() + 9., r.top() + 8., 24., 24.), a),
            None => icon(ui, pos2(r.left() + 21., r.center().y), Icon::Person, 18., white(1.)),
        }
        text(ui, at(r.left() + 41., r.top(), nw, 40.), name, font, white(1.), Align::Min);
        let heart = at(r.left() - 48., 14., 40., 40.);
        if ours {
            let b = at(r.left() + 41. + nw + 5., r.top() + 11., 72., 18.);
            ui.painter().rect_filled(b, 9, supporter::GOLD);
            text(ui, b, "Supporter", Weight::Bold.size(10.5), INK, Align::Center);
        }
        if self.pill(ui, heart, "Support Glint").clicked() { self.toggle_panel(Panel::Supporter); }
        icon(ui, heart.center(), Icon::Heart, 17., if ours { supporter::GOLD } else { white(1.) });

        if let Status::Failed(e) = self.status.clone() && self.dismissed.as_ref() != Some(&self.status) {
            let font = Weight::Medium.size(13.);
            let w = (width(ui, &e, font.clone()) + 100.).min(all.width() - 60.);
            let r = at((all.width() - w) / 2., y - 56., w, 44.);
            if self.pill(ui, r, "Open the game log").clicked() {
                open_with_desktop(paths::game_log());
                self.dismissed = Some(self.status.clone());
            }
            icon(ui, pos2(r.left() + 24., r.center().y), Icon::Warn, 17., AMBER);
            text(ui, at(r.left() + 44., r.top(), w - 88., 44.), &e, font, white(1.), Align::Min);
            if icon_button(ui, pos2(r.right() - 24., r.center().y), Icon::Close, 13., white(0.7), "Dismiss").clicked() { self.dismissed = Some(self.status.clone()); }
        }
    }

    fn play_button(&mut self, ui: &mut Ui, r: Rect) {
        let progress = self.shared.lock().unwrap().progress.clone();
        let f = progress.fraction() as f32;
        let ready = !self.status.busy();
        let (label, symbol) = match &self.status {
            Status::Idle | Status::Failed(_) => if self.seen.installed { ("Play".into(), Icon::Play) } else { ("Install and Play".into(), Icon::Down) },
            Status::Preparing => ("Preparing".into(), Icon::Wait),
            Status::Installing if progress.total.load(Relaxed) > 0 && f >= 1. => ("Finishing".into(), Icon::Close),
            Status::Installing if f > 0. => (format!("Downloading {:.0}%", f * 100.), Icon::Close),
            Status::Installing => ("Checking files".to_string(), Icon::Close),
            Status::Starting => ("Starting".into(), Icon::Wait),
            Status::Playing => ("Playing".into(), Icon::Game),
            Status::Moving if f >= 1. => ("Finishing".into(), Icon::Close),
            Status::Moving if f > 0. => (format!("Moving {:.0}%", f * 100.), Icon::Close),
            Status::Moving => ("Moving files".into(), Icon::Close),
        };
        let name = match self.status { Status::Installing => "Cancel download", Status::Moving => "Stop moving files", _ => "Play" };
        let res = self.pill(ui, r, name);
        let k = if res.is_pointer_button_down_on() { 0.7 } else { 1. };
        let paint = supporter::paint(self.cfg.looks().paint);
        if ready { ui.painter().rect_filled(r, 17, paint.gamma_multiply(k)); }
        if matches!(self.status, Status::Installing | Status::Moving) {
            let done = Rect::from_min_size(r.min, vec2(r.width() * f, r.height()));
            ui.painter().with_clip_rect(done).rect_filled(r, 17, paint.gamma_multiply(0.45));
        }
        let color = if ready { INK } else { Color32::WHITE };
        let font = Weight::Semibold.size(15.);
        let w = width(ui, &label, font.clone());
        let x = r.center().x - (w + 26.) / 2.;
        icon(ui, pos2(x + 8., r.center().y), symbol, 16., color);
        text(ui, at(x + 26., r.top(), w + 2., r.height()), &label, font, color, Align::Min);
        let enter = self.open.is_none() && self.eggs.died(Instant::now()).is_none() && self.alert.is_none() && ui.ctx().memory(|m| m.focused().is_none())
            && ready && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if res.clicked() || enter { self.press_play(); }
    }

    pub fn face(&mut self, ui: &Ui, r: Rect, a: &Account) {
        let t = self.faces.entry(a.uuid.clone()).or_insert_with(|| {
            // Enlarged here so the pixels stay square under smooth scaling.
            let small = skin_for(Some(a)).face();
            let big: Vec<u8> = (0..64 * 64).flat_map(|i| { let n = (i / 64 / 8 * 8 + i % 64 / 8) * 4; [small[n], small[n + 1], small[n + 2], 255] }).collect();
            ui.ctx().load_texture("face", ColorImage::from_rgba_unmultiplied([64, 64], &big), TextureOptions::LINEAR)
        });
        let whole = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
        ui.painter().add(egui::epaint::RectShape::filled(r, (r.width() * 0.25) as u8, Color32::WHITE).with_texture(t.id(), whole));
    }

    fn overlays(&mut self, ui: &mut Ui, all: Rect) {
        if let Some((p, inst)) = self.menu.clone() {
            if ui.interact(all, egui::Id::unique("menu cover"), Sense::click()).clicked() { self.menu = None; }
            let r = at(p.x.min(all.width() - 232.), if p.y + 46. > all.height() - 12. { p.y - 82. } else { p.y }, 220., 44.);
            self.frosted(ui, r, 13, 0.86);
            // New features go here, one row each.
            let (name, symbol) = if inst.is_some() { ("Import Mods", Icon::Import) } else { ("Customize Player", Icon::Shirt) };
            let res = press(ui, r, name);
            text(ui, at(r.left() + 16., r.top(), 160., 44.), name, Weight::Regular.size(15.), white(1.), Align::Min);
            icon(ui, pos2(r.right() - 28., r.center().y), symbol, 17., white(0.9));
            if res.clicked() {
                self.menu = None;
                let Some(inst) = inst else { return self.show(Some(Panel::Player)) };
                if inst.loader == Loader::None {
                    self.alert = Some(Alert::Notice("No mod loader".into(), format!("{} can't run mods. Make a new instance with Fabric or NeoForge.", inst.name)));
                } else { self.pick_mods(ui.ctx(), inst, true); }
            }
        }
        let ask = self.shared.lock().unwrap().java_ask.clone();
        if let Some(j) = ask {
            let answer = self.ask(ui, all, 330., &format!("Install Java {}?", j.major),
                &format!("Minecraft {} needs it. The download from Mojang is {} MB.", j.version, j.mb),
                &[("Install", AMBER), ("Don't ask again (install automatically)", AMBER), ("Cancel", AMBER)], true);
            if let Some(n) = answer {
                if n == 1 { self.cfg.auto_java = true; self.save(); }
                jobs::update(&self.shared, |s| { s.java_answer = Some(n < 2); s.java_ask = None; });
            }
            return;
        }
        let plan = self.shared.lock().unwrap().folder_ask.clone();
        if let Some(p) = plan {
            let (title, message) = p.question();
            let buttons: &[_] = if p.found { &[("Use This Folder", AMBER), ("Cancel", AMBER)] } else { &[("Move Files", AMBER), ("Start Empty There", AMBER), ("Cancel", AMBER)] };
            match self.ask(ui, all, 330., title, &message, buttons, true) {
                None => {}
                Some(n) if buttons[n].0 == "Cancel" => jobs::update(&self.shared, |s| s.folder_ask = None),
                Some(n) => { self.show(None); jobs::change_folder(&self.shared, p.clone(), p.found || n == 1); }
            }
            return;
        }
        if let Some(Alert::GameFiles) = self.alert {
            let mut buttons = vec![("Choose Another Folder", AMBER), ("Cancel", AMBER)];
            if paths::chosen().is_some() { buttons.insert(1, ("Use the Usual Folder", AMBER)); }
            if let Some(n) = self.ask(ui, all, 330., "Game files", &folder::about(), &buttons, true) {
                self.alert = None;
                match buttons[n].0 { "Cancel" => {} "Use the Usual Folder" => jobs::plan_folder(&self.shared, None), _ => self.pick_folder(ui.ctx()) }
            }
            return;
        }
        // Waits its turn, so it can't replace a question or take a click meant for a new instance.
        if self.alert.is_none() && self.open != Some(Panel::New) && let Some((title, message)) = jobs::next_boosted(&self.shared) { self.alert = Some(Alert::Notice(title, message)); }
        let (title, message, verb) = match &self.alert {
            None | Some(Alert::GameFiles) => return,
            Some(Alert::Notice(t, m)) => (t.clone(), m.clone(), None),
            Some(Alert::Boost(i, picks)) => { let (i, picks) = (i.clone(), *picks); return self.ask_mods(ui, all, i, picks); }
            Some(Alert::Skin(a, _, slim)) => ("Change your Minecraft skin?".into(), jobs::skin_question(a, *slim), Some("Change")),
            Some(Alert::DeleteInstance(i)) => (format!("Delete {}?", i.name), format!("Its worlds and mods move to the {}.", system::TRASH), Some("Delete")),
            Some(Alert::RemoveAccount(a)) => (format!("Remove {}?", a.name), "Worlds and settings stay on this computer.".into(), Some("Remove")),
            Some(Alert::RemoveMod(m)) => (format!("Remove {}?", m.title), format!("The file moves to the {}.", system::TRASH), Some("Remove")),
        };
        let choice = match verb {
            None => self.ask(ui, all, 270., &title, &message, &[("OK", AMBER)], true).map(|_| false),
            Some(v) => self.ask(ui, all, 270., &title, &message, &[("Cancel", AMBER), (v, if v == "Change" { AMBER } else { RED })], false).map(|n| n == 1),
        };
        let Some(yes) = choice else { return };
        let alert = self.alert.take();
        if yes { self.carry_out(alert.unwrap()); }
    }
    /// The speed mods with a box to tick for each. The main button does nothing while none is ticked.
    fn ask_mods(&mut self, ui: &mut Ui, all: Rect, inst: Option<Instance>, mut picks: boost::Picks) {
        const ROW: f32 = 42.;
        let (title, verb, loader) = match &inst { Some(i) => ("Add speed mods?", "Add", i.loader), None => ("Fast Mod", "Done", self.form.loader()) };
        let message = boost::question(inst.as_ref().map(|i| i.name.as_str()), loader);
        let ready = boost::any(picks);
        let buttons = [("Cancel", AMBER), (verb, if ready { AMBER } else { AMBER.gamma_multiply(0.35) })];
        let choice = self.ask_with(ui, all, 320., title, &message, &buttons, false, ROW * boost::MODS.len() as f32 + 8., |ui, r| {
            for (n, (_, name, about)) in boost::MODS.into_iter().enumerate() {
                let row = at(r.left() + 8., r.top() + n as f32 * ROW, r.width() - 16., ROW);
                if tick_box(ui, pos2(row.left() + 8., row.top() + 10.), row, name, picks[n]) { picks[n] = !picks[n]; }
                text(ui, at(row.left() + 42., row.top() + 2., 250., 20.), name, Weight::Medium.size(14.), white(1.), Align::Min);
                text(ui, at(row.left() + 42., row.top() + 20., 254., 18.), about, Weight::Regular.size(12.), white(0.65), Align::Min);
            }
        });
        let alert = Alert::Boost(inst, picks);
        match choice {
            Some(1) if ready => { self.alert = None; self.carry_out(alert); }
            Some(0) => self.alert = None,
            _ => self.alert = Some(alert),
        }
    }
    /// The centred iOS alert. Clicking outside or pressing Escape counts as cancelling.
    fn ask(&mut self, ui: &mut Ui, all: Rect, w: f32, title: &str, message: &str, buttons: &[(&str, Color32)], stacked: bool) -> Option<usize> {
        self.ask_with(ui, all, w, title, message, buttons, stacked, 0., |_, _| {})
    }
    /// The same with `extra` points for `body` to draw in, between the message and the buttons.
    #[allow(clippy::too_many_arguments)]
    fn ask_with(&mut self, ui: &mut Ui, all: Rect, w: f32, title: &str, message: &str, buttons: &[(&str, Color32)], stacked: bool, extra: f32, body: impl FnOnce(&Ui, Rect)) -> Option<usize> {
        let cancel = buttons.iter().position(|b| b.0 == "Cancel").unwrap_or(0);
        ui.painter().rect_filled(all, 0, black(0.35));
        let mut out = ui.interact(all, egui::Id::unique("alert cover"), Sense::click_and_drag()).clicked().then_some(cancel);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) { out = Some(cancel); }
        let g = ui.painter().layout(message.into(), Weight::Regular.size(13.), Color32::WHITE, w - 32.);
        let text_end = 62. + g.size().y;
        let top = text_end + extra;
        let rows = if stacked { buttons.len() } else { 1 } as f32;
        let r = Rect::from_center_size(all.center(), vec2(w, top + rows * 44.));
        self.frosted(ui, r, 14, 0.86);
        ui.interact(r, egui::Id::unique("alert body"), Sense::click_and_drag());
        text(ui, at(r.left() + 16., r.top() + 18., w - 32., 22.), title, Weight::Semibold.size(16.), white(1.), Align::Center);
        paragraph(ui, at(r.left() + 16., r.top() + 44., w - 32., 200.), message, 13., white(0.9), Align::Center);
        body(ui, at(r.left(), r.top() + text_end, w, extra));
        for (i, (label, color)) in buttons.iter().enumerate() {
            let bw = if stacked { w } else { w / buttons.len() as f32 };
            let (x, y) = if stacked { (r.left(), r.top() + top + i as f32 * 44.) } else { (r.left() + i as f32 * bw, r.top() + top) };
            let b = at(x, y, bw, 44.);
            hairline(ui, x, y, bw);
            if !stacked && i > 0 { ui.painter().rect_filled(at(x, y, 0.75, 44.), 0, white(0.13)); }
            let res = press_as(ui, b, ("alert", label), label);
            let main = i == 0;
            text(ui, b, label, if main { Weight::Semibold } else { Weight::Regular }.size(15.5), *color, Align::Center);
            if res.clicked() { out = Some(i); }
        }
        out
    }
    fn carry_out(&mut self, a: Alert) {
        match a {
            Alert::Notice(..) | Alert::GameFiles => {}
            Alert::Skin(a, png, slim) => jobs::change_skin(&self.shared, auth::client_id(&self.cfg.client_id), a, png, slim),
            Alert::Boost(Some(i), picks) => jobs::boost(&self.shared, i, picks),
            Alert::Boost(None, picks) => self.form.pick(picks),
            Alert::DeleteInstance(i) => {
                let dir = i.dir();
                if dir.exists() && let Err(e) = trash(&dir) { return self.fail(&e); }
                mods::forget(&i);
                self.cfg.remove_instance(&i.id);
            }
            Alert::RemoveAccount(a) => {
                if let Some(n) = self.cfg.accounts.iter().position(|b| *b == a) {
                    self.cfg.remove(n);
                    match a.kind { Kind::Microsoft => auth::sign_out(&a.uuid), Kind::Ely => ely::sign_out(&a.uuid), Kind::Offline => {} }
                }
            }
            Alert::RemoveMod(m) => self.form.notice = trash(&m.file).err(),
        }
        self.changed();
    }
}

impl eframe::App for Glint {
    /// Runs even while the window is minimized, so it can come back when the game closes.
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.receive(ctx);
        self.refresh();
        let playing = self.status == Status::Playing && self.cfg.hide_while_playing;
        if playing != self.minimized && (playing || !self.status.busy()) {
            self.minimized = playing;
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(playing));
        }
        // Slower in the background: there is no player to animate that anyone is looking at.
        let calm = self.minimized || !ctx.input(|i| i.focused);
        ctx.request_repaint_after(Duration::from_millis(if calm { 250 } else { 33 }));
    }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        // A big window gets bigger buttons and letters, in steps so that resizing stays smooth.
        let zoom = zoom_for(ui.ctx().content_rect().size() * ui.ctx().zoom_factor());
        if ui.ctx().zoom_factor() != zoom { ui.ctx().set_zoom_factor(zoom); }
        // Letters may sit between pixels only where the pixels are too small to see.
        let fine = ui.ctx().pixels_per_point() >= 1.5;
        if ui.style().visuals.text_options.subpixel_binning != fine { ui.ctx().all_styles_mut(|s| s.visuals.text_options.subpixel_binning = fine); }
        let all = ui.ctx().content_rect();
        self.home(ui, all);
        if self.open.is_some() { self.panel(ui, all); }
        if self.alert.is_none() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.menu.take().is_none() { self.show(None); }
        }
        self.overlays(ui, all);
        if let Some(t) = self.eggs.died(Instant::now()) { self.death(ui, all, (t * 2.).min(1.)); }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) { Glint::save(self); }
}

pub fn skin_for(a: Option<&Account>) -> Skin {
    a.and_then(|a| Skin::load(&auth::skin_path(&a.uuid))).unwrap_or_else(|| Skin::generated(a.map_or("Glint", |a| &a.name)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn big_windows_zoom_and_still_fit_the_panels() {
        assert_eq!(zoom_for(vec2(1040., 660.)), 1.);
        assert_eq!(zoom_for(vec2(1920., 1008.)), 1.25);
        for (w, h) in [(860., 620.), (1300., 780.), (1366., 700.), (1920., 1008.), (2560., 1380.), (3840., 2088.), (3840., 700.)] {
            let z = zoom_for(vec2(w, h));
            assert!(w / z >= 860. && h / z >= 620., "{w} by {h} leaves too little room");
        }
    }
}
