//! The panels that open over the player: instances, accounts, settings, mods and New Instance.
use super::{Alert, Glint, Panel, open_with_desktop, draw::*};
use crate::{access, core::{auth, boost, config::{self, Account, Instance, Kind, Loader}, install, mods::{self, Hit, Manual}}, jobs::{self, Find, Login, ModStatus, Pack, PackFrom, Results, Shared}};
use eframe::egui::{self, Align, Color32, ColorImage, Rect, Sense, TextureOptions, Ui, pos2, vec2};
use std::sync::atomic::Ordering::Relaxed;

const KINDS: [(&str, &str); 4] = [("release", "Releases"), ("snapshot", "Snapshots"), ("old_beta", "Betas"), ("old_alpha", "Alphas")];
const SHEET: egui::Vec2 = vec2(580., 440.);

/// What has been typed and picked in the panels.
pub struct Form {
    pub mod_tab: usize,
    pub mod_search: String,
    pub notice: Option<String>,
    player: String,
    id: String,
    player_error: Option<String>,
    new_tab: usize,
    name: String,
    find: String,
    pack_search: String,
    kinds: [bool; 4],
    loader: Loader,
    /// Whether the new instance gets the speed mods.
    fast: bool,
    /// Which speed mods it gets.
    picks: boost::Picks,
    chosen: Option<String>,
    /// Panels size themselves to what they showed last.
    accounts_height: f32,
}
impl Default for Form {
    fn default() -> Self {
        Self { mod_tab: 0, mod_search: String::new(), notice: None, player: String::new(), id: String::new(), player_error: None, new_tab: 0, name: String::new(),
            find: String::new(), pack_search: String::new(), kinds: [true, false, false, false], loader: Loader::Fabric, fast: false, picks: boost::ALL, chosen: None, accounts_height: 200. }
    }
}
impl Form {
    pub fn loader(&self) -> Loader { self.loader }
    /// Takes over the ticked mods, which also ticks Fast Mod.
    pub fn pick(&mut self, p: boost::Picks) { (self.picks, self.fast) = (p, true); }
    pub fn start(&mut self, s: &Shared) {
        self.new_tab = 0;
        self.fast = false;
        self.picks = boost::ALL;
        self.chosen = None;
        self.name.clear();
        self.find.clear();
        jobs::update(s, |s| if let Pack::Failed(_) = s.pack { s.pack = Pack::None });
    }
}

pub fn count(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..1_000_000 => format!("{}K", n / 1_000),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
}
fn open_page(url: &str) { if url.starts_with("https://modrinth.com/") { open_with_desktop(url); } }
/// Copies the sign-in code and opens the page that asks for it.
pub fn to_browser(ctx: &egui::Context, c: &auth::DeviceCode) {
    ctx.copy_text(c.user_code.clone());
    if c.verification_uri.starts_with("https://") { open_with_desktop(&c.verification_uri); }
}
fn centred(ui: &Ui, b: Rect, y: f32, s: &str, size: f32, color: Color32) {
    text(ui, at(b.left() + 30., b.top() + y, b.width() - 60., 22.), s, Weight::Medium.size(size), color, Align::Center);
}

impl Glint {
    pub fn panel(&mut self, ui: &mut Ui, all: Rect) {
        let Some(kind) = self.open else { return };
        let x = ((all.width() - 190. - 210. - super::DOCK * 2. - 30.) / 2.).round();
        let above = |h: f32| all.height() - 28. - super::DOCK - 12. - h;
        let rows = (self.cfg.instances.len() as f32 * 56.).clamp(56., 336.);
        let r = match kind {
            Panel::Instances => at(x, above(rows + 74.), 336., rows + 74.),
            Panel::Settings => at(all.width() - x - 336., above(476.), 336., 476.),
            Panel::Access => at(all.width() - x - 336., above(262.), 336., 262.),
            Panel::Accounts => at(all.width() - 316., 64., 300., self.form.accounts_height),
            Panel::Mods | Panel::New => at(((all.width() - SHEET.x) / 2.).round(), above(SHEET.y), SHEET.x, SHEET.y),
        };
        self.frosted(ui, r, 20, if matches!(kind, Panel::Mods | Panel::New) { 0.78 } else { 0.66 });
        // Clicks on the panel itself stay here instead of closing it.
        ui.interact(r, egui::Id::unique("panel"), Sense::click_and_drag());
        match kind {
            Panel::Instances => self.instances(ui, r, rows),
            Panel::Accounts => self.accounts(ui, r),
            Panel::Settings => self.settings(ui, r),
            Panel::Access => self.access(ui, r),
            Panel::Mods => self.mods(ui, r),
            Panel::New => self.new_instance(ui, r),
        }
    }

    // ---- Instances

    fn instances(&mut self, ui: &mut Ui, r: Rect, shown: f32) {
        let list = at(r.left() + 12., r.top() + 12., r.width() - 24., shown);
        card(ui, list);
        let all = self.cfg.instances.clone();
        if all.is_empty() { text(ui, list.shrink2(vec2(14., 0.)), "Loading versions", Weight::Regular.size(13.), white(0.75), Align::Min); }
        scroll(ui, list, "instances", all.len() as f32 * 56., |ui, p| for (n, i) in all.iter().enumerate() {
            let row = at(p.x, p.y + n as f32 * 56., list.width(), 56.);
            let note = if i.loader == Loader::None { i.version.clone() } else { format!("{}, {}", i.version, i.loader.name()) };
            if press(ui, row, &format!("Select {} {}", i.name, i.id)).clicked() {
                self.cfg.current = n;
                jobs::warm_up(i.clone());
                self.changed();
                self.show(None);
            }
            text(ui, at(row.left() + 14., row.top() + 8., 176., 21.), &i.name, Weight::Semibold.size(15.), white(1.), Align::Min);
            text(ui, at(row.left() + 14., row.top() + 29., 176., 17.), &note, Weight::Regular.size(12.), white(0.62), Align::Min);
            if n == self.cfg.current { icon(ui, pos2(row.left() + 212., row.center().y), Icon::Check, 15., AMBER); }
            let dots = pos2(row.right() - 60., row.center().y);
            if icon_button(ui, dots, Icon::Dots, 18., white(0.75), &format!("More for {} {}", i.name, i.id)).clicked() { self.menu = Some((dots + vec2(-18., 20.), i.clone())); }
            if icon_button(ui, pos2(row.right() - 22., row.center().y), Icon::Trash, 15., white(0.55), &format!("Delete {} {}", i.name, i.id)).clicked() {
                if self.status.busy() { self.fail("Close Minecraft before deleting an instance"); }
                else if jobs::is_boosting(&self.shared, i) { self.alert = Some(Alert::Notice("Adding speed mods".into(), "Wait a few seconds, then delete it.".into())); }
                else { self.alert = Some(Alert::DeleteInstance(i.clone())); }
            }
            if n > 0 { hairline(ui, row.left() + 14., row.top(), row.width() - 14.); }
        });
        if chip(ui, at(r.left() + 12., r.top() + shown + 24., r.width() - 24., 38.), "Other Instance", true) { self.show(Some(Panel::New)); }
    }

    // ---- Accounts

    fn accounts(&mut self, ui: &mut Ui, r: Rect) {
        let (l, w) = (r.left(), r.width());
        let mut y = r.top() + 16.;
        let all = self.cfg.accounts.clone();
        if !all.is_empty() {
            let list = at(l + 12., y - 4., w - 24., all.len() as f32 * 52.);
            card(ui, list);
            for (i, a) in all.iter().enumerate() {
                let row = at(list.left(), list.top() + i as f32 * 52., list.width(), 52.);
                if press(ui, row, &format!("Use {} {}", a.name, a.uuid)).clicked() { self.cfg.active = i; self.changed(); }
                self.face(ui, at(row.left() + 12., row.top() + 10., 32., 32.), a);
                text(ui, at(row.left() + 54., row.top() + 8., 145., 19.), &a.name, Weight::Semibold.size(14.), white(1.), Align::Min);
                text(ui, at(row.left() + 54., row.top() + 27., 145., 16.), if a.kind == Kind::Microsoft { "Microsoft" } else { "Offline" }, Weight::Regular.size(11.5), white(0.62), Align::Min);
                if i == self.cfg.active { icon(ui, pos2(row.left() + 218., row.center().y), Icon::Check, 15., AMBER); }
                if icon_button(ui, pos2(row.right() - 22., row.center().y), Icon::Minus, 17., white(0.6), &format!("Remove {} {}", a.name, a.uuid)).clicked() { self.alert = Some(Alert::RemoveAccount(a.clone())); }
                if i > 0 { hairline(ui, row.left() + 54., row.top(), row.width() - 54.); }
            }
            y += all.len() as f32 * 52. + 10.;
        }
        if let Login::Waiting(code) = self.login.clone() {
            paragraph(ui, at(l + 20., y, w - 40., 34.), "The code is copied. Paste it on the page that opened in your browser, then sign in there.", 13., white(0.85), Align::Min);
            text(ui, at(l + 12., y + 42., w - 24., 40.), &code.user_code, Weight::Bold.size(29.), white(1.), Align::Center);
            if chip(ui, at(l + 16., y + 94., w - 32., 36.), "Copy and Open Again", true) { to_browser(ui.ctx(), &code); }
            if chip(ui, at(l + 16., y + 138., w - 32., 32.), "Cancel", false) { jobs::cancel_sign_in(&self.shared); }
            y += 170.;
        } else {
            let res = field(ui, at(l + 16., y, w - 104., 34.), &mut self.form.player, "Offline player name", false);
            let enter = res.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if chip(ui, at(l + w - 80., y, 64., 34.), "Add", false) || enter {
                match Account::offline(&self.form.player) {
                    Ok(a) => {
                        self.cfg.add(a);
                        self.form.player.clear();
                        self.form.player_error = None;
                        self.changed();
                        self.show(None);
                    }
                    Err(e) => self.form.player_error = Some(e),
                }
            }
            let (note, color) = match &self.form.player_error { Some(e) => (e.as_str(), AMBER), None => ("Works in single-player and on servers that allow offline accounts.", white(0.62)) };
            paragraph(ui, at(l + 20., y + 40., w - 40., 34.), note, 11.5, color, Align::Min);
            y += 84.;
            hairline(ui, l + 20., y, w - 40.);
            y += 14.;
            match auth::client_id(&self.cfg.client_id) {
                Some(id) => {
                    let waiting = matches!(self.login, Login::Requesting);
                    if chip(ui, at(l + 16., y, w - 32., 36.), if waiting { "Contacting Microsoft" } else { "Sign In with Microsoft" }, true) && !waiting { jobs::sign_in(&self.shared, id); }
                    y += 36.;
                    if let Login::Failed(e) = &self.login {
                        y += 14. + paragraph(ui, at(l + 20., y + 8., w - 40., 50.), e, 12., AMBER, Align::Min);
                        if let Some((name, url)) = auth::help(e) { if chip(ui, at(l + 16., y, w - 32., 34.), name, false) { open_with_desktop(url); } y += 34.; }
                    }
                }
                None => {
                    paragraph(ui, at(l + 20., y, w - 40., 50.), auth::NEED_ID, 12., white(0.75), Align::Min);
                    if chip(ui, at(l + 16., y + 56., w - 32., 34.), "Get a Client ID", false) { open_with_desktop(auth::GET_ID); }
                    if chip(ui, at(l + 16., y + 98., w - 32., 34.), "Ask Mojang to Approve It", false) { open_with_desktop(auth::APPROVE_ID); }
                    field(ui, at(l + 16., y + 140., w - 32., 34.), &mut self.form.id, "Paste the client ID", false);
                    // Only a whole ID counts, so the panel doesn't change while someone types.
                    if auth::looks_like_id(&self.form.id) { self.cfg.client_id = std::mem::take(&mut self.form.id).trim().into(); self.save(); }
                    y += 174.;
                }
            }
        }
        let height = y + 16. - r.top();
        if height != self.form.accounts_height { self.form.accounts_height = height; ui.ctx().request_repaint(); }
    }

    // ---- Settings

    /// Turning it on asks first, because it downloads mods.
    fn toggle_boost(&mut self, inst: Instance) {
        self.stale = true;
        if self.status.busy() { self.alert = Some(Alert::Notice("Minecraft is busy".into(), "Close the game first, then try again.".into())); }
        else if inst.loader == Loader::None { self.alert = Some(Alert::Notice("No mod loader".into(), format!("{} can't run mods. Press the puzzle button to add Fabric first.", inst.name))); }
        else if !self.seen.boost { self.settle(); let i = self.instance().unwrap_or(inst); let p = boost::picks(&i); self.alert = Some(Alert::Boost(Some(i), p)); }
        else if let Err(e) = boost::turn_off(&inst) { self.alert = Some(Alert::Notice("Couldn't turn it off".into(), e)); }
    }
    fn settings(&mut self, ui: &mut Ui, r: Rect) {
        let (l, t, w) = (r.left() + 12., r.top(), r.width() - 24.);
        card(ui, at(l, t + 12., w, 78.));
        text(ui, at(l + 14., t + 22., 150., 20.), "Memory", Weight::Medium.size(14.), white(1.), Align::Min);
        text(ui, at(l + w - 114., t + 22., 100., 20.), &format!("{:.1} GB", self.cfg.memory_mb as f32 / 1024.), Weight::Regular.size(14.), white(0.7), Align::Max);
        // Leave the system a quarter; past that the whole computer starts swapping.
        let top = (config::system_memory_mb() / 4 * 3).max(1280) as f32;
        let track = at(l + 26., t + 62., w - 52., 4.);
        let res = ui.interact(track.expand2(vec2(14., 12.)), egui::Id::unique("memory"), Sense::click_and_drag());
        res.widget_info(|| egui::WidgetInfo::slider(true, self.cfg.memory_mb as f64, "Memory for Minecraft"));
        if let Some(p) = res.interact_pointer_pos() {
            let f = ((p.x - track.left()) / track.width()).clamp(0., 1.);
            self.cfg.memory_mb = ((1024. + f * (top - 1024.)) / 256.).round() as u32 * 256;
        }
        if res.drag_stopped() || res.clicked() { self.save(); }
        let x = track.left() + track.width() * ((self.cfg.memory_mb as f32 - 1024.) / (top - 1024.)).clamp(0., 1.);
        ui.painter().rect_filled(track, 2, white(0.22));
        ui.painter().rect_filled(Rect::from_min_max(track.min, pos2(x, track.bottom())), 2, AMBER);
        ui.painter().circle_filled(pos2(x, track.center().y), 11., Color32::WHITE);

        card(ui, at(l, t + 100., w, 138.));
        for (i, name) in ["Minimize while playing", "Install Java automatically"].into_iter().enumerate() {
            let y = t + 100. + i as f32 * 46.;
            text(ui, at(l + 14., y, 210., 46.), name, Weight::Medium.size(14.), white(1.), Align::Min);
            let on = if i == 0 { self.cfg.hide_while_playing } else { self.cfg.auto_java };
            if toggle(ui, pos2(l + w - 63., y + 7.5), name, on) {
                if i == 0 { self.cfg.hide_while_playing = !on } else { self.cfg.auto_java = !on }
                self.save();
            }
        }
        hairline(ui, l + 14., t + 146., w - 14.);
        hairline(ui, l + 14., t + 192., w - 14.);
        text(ui, at(l + 14., t + 192., 210., 46.), "Boost FPS", Weight::Medium.size(14.), white(1.), Align::Min);
        if let Some(inst) = self.instance() {
            if self.seen.boosting { text(ui, at(l + w - 114., t + 192., 100., 46.), "Adding", Weight::Regular.size(14.), white(0.6), Align::Max); }
            else if toggle(ui, pos2(l + w - 63., t + 199.5), "Boost FPS", self.seen.boost) { self.toggle_boost(inst); }
        }

        card(ui, at(l, t + 248., w, 144.));
        for (i, (name, symbol)) in [("Accessibility", Icon::Access), ("Open mods folder", Icon::Puzzle), ("Open game folder", Icon::Folder), ("Repair and update this instance", Icon::Refresh)].into_iter().enumerate() {
            let row = at(l, t + 248. + i as f32 * 36., w, 36.);
            let res = press(ui, row, name);
            icon(ui, pos2(l + 22., row.center().y), symbol, 16., white(0.8));
            text(ui, at(l + 42., row.top(), 240., 36.), name, Weight::Medium.size(14.), white(1.), Align::Min);
            if i > 0 { hairline(ui, l + 42., row.top(), w - 42.); }
            if i == 0 { if res.clicked() { self.show(Some(Panel::Access)); } continue; }
            let Some(inst) = self.instance().filter(|_| res.clicked()) else { continue };
            match i {
                3 => if !self.status.busy() { install::forget(&inst); self.changed(); self.show(None); },
                _ => {
                    let dir = if i == 1 { inst.mods() } else { inst.dir() };
                    let _ = std::fs::create_dir_all(&dir);
                    open_with_desktop(dir);
                }
            }
        }
        text(ui, at(l + 14., t + 403., 200., 18.), "Microsoft client ID", Weight::Medium.size(12.), white(0.7), Align::Min);
        let res = field(ui, at(l + 4., t + 426., w - 8., 34.), &mut self.cfg.client_id, "Paste from Azure", false);
        if res.changed() { self.cfg.client_id = self.cfg.client_id.trim().into(); self.save(); }
    }

    // ---- Mods

    fn access(&mut self, ui: &mut Ui, r: Rect) {
        let (l, t, w) = (r.left() + 12., r.top(), r.width() - 24.);
        text(ui, at(r.left(), t + 16., r.width(), 22.), "Accessibility", Weight::Semibold.size(16.), white(1.), Align::Center);
        let back = at(l, t + 10., 70., 34.);
        if press(ui, back, "Back to Settings").clicked() { return self.show(Some(Panel::Settings)); }
        text(ui, back.translate(vec2(6., 0.)), "Back", Weight::Regular.size(15.), AMBER, Align::Min);
        card(ui, at(l, t + 52., w, 198.));
        let rows = [("Reduce flashing and motion", access::CALM_NOTE, self.cfg.calm, access::system_calm()), ("Higher contrast", access::CONTRAST_NOTE, self.cfg.contrast, access::system_contrast())];
        for (i, (name, about, on, system)) in rows.into_iter().enumerate() {
            let (y, system) = (t + 52. + i as f32 * 112., system && !on);
            if i > 0 { hairline(ui, l + 14., y - 2., w - 14.); }
            text(ui, at(l + 14., y, 226., 46.), name, Weight::Medium.size(14.), white(1.), Align::Min);
            paragraph(ui, at(l + 14., y + 42., w - 28., 60.), if system { "On, because your system's settings ask for it." } else { about }, 12., white(0.7), Align::Min);
            if system { text(ui, at(l + w - 114., y, 100., 46.), "On", Weight::Regular.size(14.), white(0.6), Align::Max); continue; }
            if toggle(ui, pos2(l + w - 63., y + 7.5), name, on) {
                if i == 0 { self.cfg.calm = !on } else { self.cfg.contrast = !on }
                access::choose(self.cfg.calm, self.cfg.contrast);
                self.save();
            }
        }
    }

    fn mods(&mut self, ui: &mut Ui, r: Rect) {
        let (l, t, w) = (r.left(), r.top(), r.width());
        let Some(inst) = self.instance() else { return centred(ui, r, 200., "Loading versions", 14., white(0.75)) };
        ui.painter().rect_filled(at(r.center().x - 18., t + 6., 36., 5.), 3, white(0.3));
        text(ui, at(l + 20., t + 18., 200., 34.), "Mods", Weight::Bold.size(25.), white(1.), Align::Min);
        if inst.loader == Loader::None {
            centred(ui, r, 170., "This instance has no mod loader, so it can't run mods.", 14., white(0.75));
            if chip(ui, at(r.center().x - 70., t + 214., 140., 34.), "Add Fabric", true) {
                self.settle();
                let n = self.cfg.current;
                if let Some(i) = self.cfg.instances.get_mut(n) { i.loader = Loader::Fabric; }
                self.changed();
                self.show(Some(Panel::Mods));
            }
            return;
        }
        if chip(ui, at(l + w - 116., t + 20., 96., 30.), "Add File", false) { self.pick_mods(ui.ctx(), inst.clone(), false); }
        if let Some(i) = segmented(ui, at(l + 20., t + 58., w - 40., 32.), &["Browse", "Installed"], self.form.mod_tab) { self.form.mod_tab = i; self.stale = true; }
        if self.form.mod_tab == 1 { return self.installed_mods(ui, Rect::from_min_max(pos2(l, t + 98.), r.max - vec2(0., 8.)), &inst); }
        if field(ui, at(l + 20., t + 98., w - 40., 34.), &mut self.form.mod_search, "Search Modrinth", true).changed() { self.search_mods(); }
        let area = Rect::from_min_max(pos2(l, t + 142.), r.max - vec2(0., 8.));
        let hits = match self.results.clone() {
            Results::Loading => return centred(ui, area, 120., "Loading mods", 14., white(0.75)),
            Results::Failed(e) => { if self.retry(ui, area, &e) { self.search_mods(); } return }
            Results::Ready(h) if h.is_empty() => return centred(ui, area, 120., &format!("No {} mods found for Minecraft {}.", inst.loader.name(), inst.version), 14., white(0.75)),
            Results::Ready(h) => h,
        };
        let status = self.shared.lock().unwrap().mods.status.clone();
        let of = |h: &Hit| status.get(&(inst.id.clone(), h.id.clone()));
        let extra = |h: &Hit| if let Some(ModStatus::Manual(m)) = of(h) { m.len() as f32 * 44. } else { 0. };
        let height = hits.iter().map(|h| 68. + extra(h)).sum();
        scroll(ui, area, "mod results", height, |ui, p| {
            let mut y = p.y;
            for h in &hits {
                self.hit(ui, p.x, y, w, h);
                let button = at(p.x + w - 94., y + 20., 74., 28.);
                match of(h) {
                    Some(ModStatus::Working) => text(ui, button, "Loading", Weight::Medium.size(13.), white(0.6), Align::Center),
                    Some(ModStatus::Manual(list)) => {
                        if get(ui, button, "PAGE", &format!("Open the page for {}", h.title)) { open_page(&h.page); }
                        // The link sits under the mod it belongs to, required mods included.
                        for (i, m) in list.iter().enumerate() { by_hand(ui, at(p.x + 82., y + 68. + i as f32 * 44., 400., 44.), m); }
                    }
                    _ if self.seen.have.contains(&h.id) => icon(ui, button.center(), Icon::Check, 16., white(0.6)),
                    _ => if get(ui, button, "GET", &format!("Get {}", h.title)) { jobs::install_mod(&self.shared, h.clone(), inst.clone()); }
                }
                y += 68. + extra(h);
                hairline(ui, p.x + 82., y, w - 82.);
            }
        });
    }
    fn installed_mods(&mut self, ui: &mut Ui, area: Rect, inst: &Instance) {
        let (local, missing) = (std::mem::take(&mut self.seen.local), std::mem::take(&mut self.seen.missing));
        let w = area.width();
        if local.is_empty() && missing.is_empty() && self.form.notice.is_none() { centred(ui, area, 150., &format!("No mods for Minecraft {} yet.", inst.version), 14., white(0.75)); }
        let notice = self.form.notice.clone();
        let height = local.len() as f32 * 56. + missing.len() as f32 * 44. + if notice.is_some() { 30. } else { 0. };
        scroll(ui, area, "installed mods", height, |ui, p| {
            let mut y = p.y;
            if let Some(n) = &notice { text(ui, at(p.x + 20., y, w - 40., 24.), n, Weight::Medium.size(12.5), AMBER, Align::Min); y += 30.; }
            for m in &missing { by_hand(ui, at(p.x + 20., y, w - 40., 44.), m); y += 44.; }
            for m in &local {
                let a = if m.enabled { 1. } else { 0.5 };
                text(ui, at(p.x + 20., y + 8., 380., 20.), &m.title, Weight::Semibold.size(15.), white(a), Align::Min);
                text(ui, at(p.x + 20., y + 28., 380., 17.), &m.detail, Weight::Regular.size(12.), white(0.6 * a), Align::Min);
                let name = m.file.display().to_string();
                if toggle(ui, pos2(p.x + w - 115., y + 12.5), &name, m.enabled) { self.form.notice = mods::set_enabled(m, !m.enabled).err(); self.stale = true; }
                if icon_button(ui, pos2(p.x + w - 32., y + 28.), Icon::Trash, 16., RED, &format!("Remove {name}")).clicked() { self.alert = Some(Alert::RemoveMod(m.clone())); }
                y += 56.;
                hairline(ui, p.x + 20., y, w - 20.);
            }
        });
        if !self.stale { (self.seen.local, self.seen.missing) = (local, missing); }
    }
    /// The part of a search result that mods and packs share.
    fn hit(&mut self, ui: &Ui, x: f32, y: f32, w: f32, h: &Hit) {
        let r = at(x + 20., y + 9., 50., 50.);
        ui.painter().rect_filled(r, 11, white(0.12));
        if let Some(url) = &h.icon {
            let t = self.icons.entry(mods::icon_path(url)).or_insert_with_key(|p| {
                let i = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.decode().ok()?.thumbnail(128, 128).into_rgba8();
                Some(ui.ctx().load_texture("icon", ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()), TextureOptions::LINEAR))
            });
            if let Some(t) = t {
                let whole = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
                ui.painter().add(egui::epaint::RectShape::filled(r, 11, Color32::WHITE).with_texture(t.id(), whole));
            }
        }
        let tw = w - 82. - 106.;
        text(ui, at(x + 82., y + 7., tw, 20.), &h.title, Weight::Semibold.size(15.), white(1.), Align::Min);
        text(ui, at(x + 82., y + 26., tw, 18.), &h.summary, Weight::Regular.size(12.5), white(0.7), Align::Min);
        text(ui, at(x + 82., y + 44., tw, 16.), &format!("{} downloads, by {}", count(h.downloads), h.author), Weight::Regular.size(11.), white(0.5), Align::Min);
    }
    fn retry(&self, ui: &Ui, area: Rect, e: &str) -> bool {
        centred(ui, area, 100., e, 14., white(0.75));
        chip(ui, at(area.center().x - 60., area.top() + 134., 120., 34.), "Try Again", true)
    }

    // ---- New Instance

    fn new_instance(&mut self, ui: &mut Ui, r: Rect) {
        let (l, t, w) = (r.left(), r.top(), r.width());
        ui.painter().rect_filled(at(r.center().x - 18., t + 6., 36., 5.), 3, white(0.3));
        text(ui, at(l, t + 22., w, 22.), "New Instance", Weight::Semibold.size(16.), white(1.), Align::Center);
        let bar = |ui: &Ui, x: f32, s: &str, weight: Weight, a: Align| {
            let b = at(l + x, t + 16., 80., 34.);
            text(ui, b, s, weight.size(15.), AMBER, a);
            press(ui, b, s).clicked()
        };
        if bar(ui, 20., "Cancel", Weight::Regular, Align::Min) { return self.show(Some(Panel::Instances)); }
        let body = Rect::from_min_max(pos2(l, t + 98.), r.max);
        if let Pack::Working(title, p) = self.pack.clone() {
            centred(ui, body, 90., &format!("Downloading {title}"), 16., white(1.));
            centred(ui, body, 116., &format!("{:.0}%", p.fraction() * 100.), 14., white(0.7));
            if chip(ui, at(r.center().x - 60., body.top() + 156., 120., 34.), "Stop", false) { p.cancel.store(true, Relaxed); }
            return;
        }
        if let Some(i) = segmented(ui, at(l + 20., t + 58., w - 40., 32.), &["Custom", "Modrinth", "Import"], self.form.new_tab) {
            self.form.new_tab = i;
            if i == 1 { self.search_packs(); }
        }
        let failed = if let Pack::Failed(e) = &self.pack { Some(e.clone()) } else { None };
        match self.form.new_tab {
            0 => {
                let version = self.versions(ui, body);
                if bar(ui, w - 100., "Create", Weight::Semibold, Align::Max) && let Some(v) = version {
                    let i = Instance::new(&self.form.name, &v, self.form.loader);
                    let fast = self.form.fast && i.loader != Loader::None;
                    self.finish(i.clone());
                    // Only if it was really made.
                    if fast && self.instance().is_some_and(|x| x.id == i.id) { jobs::boost(&self.shared, i, self.form.picks); }
                }
            }
            1 => self.packs(ui, body, failed),
            _ => {
                centred(ui, body, 90., "Open a Fabric or NeoForge pack you exported or downloaded from Modrinth.", 14., white(0.75));
                if chip(ui, at(r.center().x - 85., body.top() + 124., 170., 34.), "Choose .mrpack File", true) { self.pick_pack(ui.ctx()); }
                if let Some(e) = failed { centred(ui, body, 174., &e, 13., AMBER); }
            }
        }
    }
    fn search_packs(&self) { jobs::search_mods(&self.shared, Find::Packs, self.form.pack_search.clone()); }

    /// Draws the Custom tab. Gives the version Create will use: the picked one while listed, else the first.
    fn versions(&mut self, ui: &mut Ui, b: Rect) -> Option<String> {
        let (l, t) = (b.left(), b.top());
        let f = &self.form;
        let q = f.find.trim().to_lowercase();
        let rows: Vec<(String, String)> = self.catalog.iter().flat_map(|c| c.manifest.versions.iter().filter(|v| {
            KINDS.iter().zip(f.kinds).any(|((k, _), on)| on && *k == v.kind) && c.supports(f.loader, &v.id) && v.id.to_lowercase().contains(&q)
        })).map(|v| (v.id.clone(), v.release_time.get(..10).unwrap_or("").to_string())).collect();
        let version = f.chosen.clone().filter(|c| rows.iter().any(|r| r.0 == *c)).or(rows.first().map(|r| r.0.clone()));

        // The hint is the name an unnamed instance gets.
        field_named(ui, "instance name", at(l + 20., t + 2., 330., 34.), &mut self.form.name, version.as_deref().unwrap_or("Name"), false);
        field(ui, at(l + 20., t + 44., 330., 34.), &mut self.form.find, "Search versions", true);
        let list = at(l + 12., t + 86., 346., b.height() - 144.);
        if rows.is_empty() {
            let s = if self.catalog.is_some() { "No versions match." } else { self.catalog_error.as_deref().unwrap_or("Loading versions") };
            paragraph(ui, at(l + 24., t + 92., 320., 60.), s, 13., white(0.75), Align::Min);
        }
        scroll(ui, list, "versions", rows.len() as f32 * 36., |ui, p| {
            let seen = ui.clip_rect();
            for (n, (id, date)) in rows.iter().enumerate() {
                let row = at(p.x, p.y + n as f32 * 36., 332., 36.);
                if !row.intersects(seen) { continue; }
                let on = version.as_ref() == Some(id);
                if on { ui.painter().rect_filled(row, 8, white(0.16)); }
                if press(ui, row, &format!("Version {id}")).clicked() { self.form.chosen = Some(id.clone()); }
                text(ui, at(row.left() + 12., row.top(), 170., 36.), id, if on { Weight::Semibold } else { Weight::Regular }.size(14.), white(1.), Align::Min);
                text(ui, at(row.left() + 185., row.top(), 100., 36.), date, Weight::Regular.size(12.5), white(0.6), Align::Max);
                if on { icon(ui, pos2(row.right() - 22., row.center().y), Icon::Check, 14., AMBER); }
            }
        });
        let can = self.form.loader != Loader::None;
        let on = self.form.fast && can;
        let row = at(l + 12., b.bottom() - 54., 346., 44.);
        if tick_box(ui, pos2(row.left() + 8., row.top() + 11.), row, "Fast Mod", on) && can { self.form.fast = !on; }
        if can {
            // Added after the row, so a click on it doesn't tick the box as well.
            let b = at(row.right() - 78., row.top(), 78., 44.);
            if press(ui, b, "Choose speed mods").clicked() { self.alert = Some(Alert::Boost(None, self.form.picks)); }
            text(ui, at(b.left(), b.top(), 66., 44.), "Choose", Weight::Medium.size(14.), AMBER, Align::Max);
        }
        text(ui, at(row.left() + 42., row.top() + 3., 290., 20.), "Fast Mod", Weight::Medium.size(14.), white(if can { 1. } else { 0.45 }), Align::Min);
        text(ui, at(row.left() + 42., row.top() + 22., 226., 18.), &if can { boost::note(self.form.picks) } else { "Needs Fabric or NeoForge".into() }, Weight::Regular.size(12.), white(if can { 0.65 } else { 0.4 }), Align::Min);

        let section = |ui: &Ui, y: f32, title: &str, rows: &[(&str, bool)]| {
            text(ui, at(l + 384., t + y, 170., 16.), title, Weight::Regular.size(12.), white(0.6), Align::Min);
            card(ui, at(l + 370., t + y + 20., 190., rows.len() as f32 * 36.));
            let mut picked = None;
            for (i, (s, on)) in rows.iter().enumerate() {
                let row = at(l + 370., t + y + 20. + i as f32 * 36., 190., 36.);
                if press(ui, row, s).clicked() { picked = Some(i); }
                text(ui, at(row.left() + 14., row.top(), 130., 36.), s, Weight::Regular.size(14.), white(1.), Align::Min);
                if *on { icon(ui, pos2(row.right() - 22., row.center().y), Icon::Check, 14., AMBER); }
                if i > 0 { hairline(ui, row.left() + 14., row.top(), 176.); }
            }
            picked
        };
        let kinds: Vec<_> = KINDS.iter().zip(self.form.kinds).map(|((_, s), on)| (*s, on)).collect();
        if let Some(i) = section(ui, 4., "SHOW", &kinds) { self.form.kinds[i] = !self.form.kinds[i]; }
        let loaders = Loader::ALL.map(|x| (x.name(), x == self.form.loader));
        if let Some(i) = section(ui, 180., "MOD LOADER", &loaders) { self.form.loader = Loader::ALL[i]; }
        version
    }

    fn packs(&mut self, ui: &mut Ui, b: Rect, failed: Option<String>) {
        if field(ui, at(b.left() + 20., b.top(), b.width() - 40., 34.), &mut self.form.pack_search, "Search Modrinth packs", true).changed() { self.search_packs(); }
        let mut top = 44.;
        if let Some(e) = failed { centred(ui, b, 40., &e, 13., AMBER); top += 22.; }
        let hits = match self.results.clone() {
            Results::Loading => return centred(ui, b, 130., "Loading packs", 14., white(0.75)),
            Results::Failed(e) => { if self.retry(ui, b, &e) { self.search_packs(); } return }
            Results::Ready(h) if h.is_empty() => return centred(ui, b, 130., "No packs found.", 14., white(0.75)),
            Results::Ready(h) => h,
        };
        let area = Rect::from_min_max(pos2(b.left(), b.top() + top), b.max - vec2(0., 8.));
        scroll(ui, area, "pack results", hits.len() as f32 * 68., |ui, p| for (i, h) in hits.iter().enumerate() {
            let y = p.y + i as f32 * 68.;
            self.hit(ui, p.x, y, b.width(), h);
            if get(ui, at(p.x + b.width() - 94., y + 20., 74., 28.), "GET", &format!("Get {}", h.title)) { jobs::install_pack(&self.shared, PackFrom::Modrinth(h.clone())); }
            hairline(ui, p.x + 82., y + 68., b.width() - 82.);
        });
    }
}

/// A mod that has to be downloaded by hand: why, and the link to its page.
fn by_hand(ui: &Ui, r: Rect, m: &Manual) {
    text(ui, at(r.left(), r.top() + 2., r.width(), 18.), &format!("{}: {}", m.title, m.reason), Weight::Medium.size(12.), AMBER, Align::Min);
    let link = at(r.left(), r.top() + 20., r.width(), 18.);
    text(ui, link, &m.page, Weight::Medium.size(12.), BLUE, Align::Min);
    if press(ui, link, &format!("Open {}", m.page)).clicked() { open_page(&m.page); }
}
