//! The window behind the heart: a box for the supporter code, then the looks it opens. Also choosing a skin.
use super::{Alert, Glint, Panel, Picked, draw::*, open_with_desktop};
use crate::{core::{config::{Account, Kind}, supporter::{self, Looks}}, jobs};
use eframe::egui::{self, Align, Color32, ColorImage, Rect, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, pos2, vec2};

pub const GOLD: Color32 = Color32::from_rgb(255, 204, 66);
pub fn paint(n: usize) -> Color32 { let [r, g, b] = supporter::PAINTS[n].1; Color32::from_rgb(r, g, b) }

#[derive(Default)]
pub struct Shelf { typed: String, wrong: bool, small: Vec<TextureHandle> }

/// The big picture of a scene, and the soft, saturated copy that frosted panels show behind them.
pub fn scenery(ctx: &egui::Context, n: usize) -> (TextureHandle, TextureHandle) {
    let picture = image::load_from_memory(supporter::SCENES[n].picture).unwrap();
    let texture = |name: &str, i: image::RgbaImage| ctx.load_texture(name,
        ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()), TextureOptions::LINEAR);
    let soft = image::imageops::blur(&picture.thumbnail(160, 100).into_rgba8(), 5.);
    (texture("backdrop", picture.into_rgba8()), texture("frost", soft))
}
fn ring(ui: &Ui, r: Rect, radius: u8, color: Color32) { ui.painter().rect_stroke(r, radius, Stroke::new(2.5, color), StrokeKind::Outside); }
fn heading(ui: &Ui, r: Rect, y: f32, s: &str) { text(ui, at(r.left() + 24., r.top() + y, 180., 18.), s, Weight::Semibold.size(13.), white(0.85), Align::Min); }

impl Glint {
    pub fn supporter_height(&self) -> f32 { if self.cfg.is_supporter() { 360. } else { 318. } }
    pub fn supporter_closed(&mut self) { self.shelf.typed.clear(); self.shelf.wrong = false; }
    pub fn change_looks(&mut self, f: impl FnOnce(&mut Looks)) {
        self.cfg.looks = self.cfg.looks();
        f(&mut self.cfg.looks);
        // A skin that has gone missing can't be worn.
        if self.cfg.looks.own_skin && !supporter::own_skin().exists() { self.cfg.looks.own_skin = false; }
        self.changed();
    }
    pub fn supporter(&mut self, ui: &mut Ui, r: Rect) {
        let ours = self.cfg.is_supporter();
        let row = move |y: f32, h: f32| at(r.left() + 24., r.top() + y, r.width() - 48., h);
        text(ui, row(16., 22.), if ours { "Thank You for Your Support" } else { "Support Glint" }, Weight::Semibold.size(16.), white(1.), Align::Center);
        if chip(ui, row(r.height() - 50., 34.), "Done", false) { return self.show(None); }
        if ours { return self.looks_page(ui, r); }
        paragraph(ui, row(48., 84.), supporter::ABOUT, 12.5, white(0.8), Align::Center);
        if chip(ui, row(130., 36.), "Buy a Coffee", true) { self.alert = Some(Alert::Notice(jobs::DONATE.0.into(), jobs::DONATE.1.into())); }
        let b = row(178., 34.);
        let res = field(ui, b.with_max_x(b.right() - 80.), &mut self.shelf.typed, "Supporter code", false);
        let enter = res.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (chip(ui, b.with_min_x(b.right() - 72.), "Unlock", false) || enter) && !self.shelf.typed.is_empty() {
            match supporter::check(&self.shelf.typed) {
                Some(c) => { self.cfg.supporter = c; self.supporter_closed(); self.changed(); }
                None => self.shelf.wrong = true,
            }
        }
        let (note, color) = if self.shelf.wrong { (supporter::WRONG, AMBER) } else { (supporter::WHERE, white(0.7)) };
        paragraph(ui, row(222., 34.), note, 12., color, Align::Center);
    }
    fn looks_page(&mut self, ui: &mut Ui, r: Rect) {
        if self.shelf.small.is_empty() {
            self.shelf.small = supporter::SCENES.iter().map(|s| {
                let i = image::load_from_memory(s.small).unwrap().into_rgba8();
                ui.ctx().load_texture(s.name, ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()), TextureOptions::LINEAR)
            }).collect();
        }
        let looks = self.cfg.looks();
        heading(ui, r, 48., "Background");
        for n in 0..supporter::CHOICES {
            let tile = at(r.left() + 24. + (n % 3) as f32 * 100., r.top() + 72. + (n / 3) as f32 * 82., 92., 78.);
            let v = at(tile.left() + 3., tile.top() + 3., 86., 52.);
            // Cut to the shape of the tile, so the picture isn't squeezed.
            let whole = Rect::from_center_size(pos2(0.5, 0.5), vec2(1., (52. / 86.) * 1.6));
            ui.painter().add(egui::epaint::RectShape::filled(v, 9, Color32::WHITE).with_texture(self.shelf.small[supporter::scene(n)].id(), whole));
            let on = n == looks.scene;
            if on { ring(ui, v, 9, AMBER); }
            let name = supporter::choice_name(n);
            text(ui, at(tile.left(), tile.top() + 60., 92., 16.), name, Weight::Medium.size(11.5), white(if on { 1. } else { 0.75 }), Align::Center);
            if press(ui, tile, &format!("{name} background")).clicked() { self.change_looks(|l| l.scene = n); }
        }
        heading(ui, r, 242., "Play button");
        for (n, (name, _)) in supporter::PAINTS.iter().enumerate() {
            let dot = at(r.left() + 24. + n as f32 * 51.6, r.top() + 264., 34., 34.);
            ui.painter().circle_filled(dot.center(), 14., paint(n));
            if n == looks.paint { ui.painter().circle_stroke(dot.center(), 16.5, Stroke::new(2., Color32::WHITE)); }
            if press(ui, dot, &format!("{name} Play button")).clicked() { self.change_looks(|l| l.paint = n); }
        }
    }

    /// Supporters get three rows where others get one button.
    fn below(&self) -> f32 { if self.cfg.is_supporter() { 48. } else { 0. } }
    pub fn player_height(&self) -> f32 { self.below() + if self.cfg.account().is_some_and(|a| a.kind == Kind::Microsoft) { 296. } else { 264. } }
    /// Customize Player, behind the ••• next to the account. It sits at the side, so the player stays in view.
    pub fn customize(&mut self, ui: &mut Ui, r: Rect) {
        let (l, t, w) = (r.left(), r.top(), r.width());
        text(ui, at(l, t + 16., w, 22.), "Customize Player", Weight::Semibold.size(16.), white(1.), Align::Center);
        if self.cfg.is_supporter() {
            let looks = self.cfg.looks();
            card(ui, at(l + 12., t + 52., w - 24., 144.));
            text(ui, at(l + 26., t + 52., 110., 48.), "Skin in Glint", Weight::Medium.size(14.), white(1.), Align::Min);
            if looks.own_skin && chip(ui, at(l + 128., t + 61., 72., 30.), "Remove", false) { self.change_looks(|l| l.own_skin = false); self.reskin(); }
            if chip(ui, at(l + 206., t + 61., 72., 30.), "Choose", false) { self.pick_skin(ui.ctx(), None); }
            hairline(ui, l + 26., t + 100., w - 38.);
            text(ui, at(l + 26., t + 100., 150., 48.), "Sparkles", Weight::Medium.size(14.), white(1.), Align::Min);
            if toggle(ui, pos2(r.right() - 24. - 51., t + 108.5), "Sparkles", looks.sparkles) { self.change_looks(|l| l.sparkles = !l.sparkles); }
            hairline(ui, l + 26., t + 148., w - 38.);
            text(ui, at(l + 26., t + 148., 150., 48.), "Snow", Weight::Medium.size(14.), white(1.), Align::Min);
            if toggle(ui, pos2(r.right() - 24. - 51., t + 156.5), "Snow", looks.snow) { self.change_looks(|l| l.snow = !l.snow); }
        } else {
            paragraph(ui, at(l + 20., t + 56., w - 40., 36.), supporter::PLAYER, 12.5, white(0.8), Align::Center);
            if chip(ui, at(l + 16., t + 106., w - 32., 36.), "Support Glint", true) { return self.show(Some(Panel::Supporter)); }
        }
        let t = t + self.below();
        let account = self.cfg.account().cloned();
        text(ui, at(l + 20., t + 166., w - 40., 18.), "Skin in Minecraft", Weight::Medium.size(14.), white(1.), Align::Min);
        paragraph(ui, at(l + 20., t + 188., w - 40., 34.), supporter::skin_note(account.as_ref().map(|a| a.kind)), 12., white(0.7), Align::Min);
        if account.as_ref().is_some_and(|a| a.kind == Kind::Microsoft) && chip(ui, at(l + 16., t + 214., w - 32., 34.), "Change Minecraft Skin", false) { self.pick_skin(ui.ctx(), account); }
        let link = at(l + 16., r.bottom() - 38., w - 32., 28.);
        if press(ui, link, supporter::SKIN_HELP.0).clicked() { open_with_desktop(supporter::SKIN_HELP.1); }
        text(ui, link, supporter::SKIN_HELP.0, Weight::Medium.size(12.5), AMBER, Align::Center);
    }

    /// With an account, the skin is for Minecraft. Without one, it's for the player in Glint.
    pub fn pick_skin(&self, ctx: &egui::Context, a: Option<Account>) {
        if a.as_ref().is_some_and(|a| a.kind != Kind::Microsoft) { return; }
        let (tx, ctx) = (self.picked.0.clone(), ctx.clone());
        std::thread::spawn(move || {
            if let Some(f) = rfd::FileDialog::new().set_title("Choose a Minecraft skin (a PNG file)").add_filter("Skin", &["png"]).pick_file() {
                let _ = tx.send(Picked::Skin(a, f));
                ctx.request_repaint();
            }
        });
    }
    pub fn use_skin(&mut self, a: Option<Account>, f: std::path::PathBuf) {
        let problem = match a {
            Some(a) => match supporter::skin_file(&f) { Ok((png, slim)) => { self.alert = Some(Alert::Skin(a, png, slim)); return; } Err(e) => e },
            None => match supporter::set_own_skin(&f) { Ok(()) => { self.change_looks(|l| l.own_skin = true); return self.reskin(); } Err(e) => e },
        };
        self.alert = Some(Alert::Notice("Couldn't use that skin".into(), problem));
    }
    pub fn reskin(&mut self) { self.faces.clear(); self.player = None; self.stale = true; }
}
