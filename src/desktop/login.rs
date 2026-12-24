//! The windows that add a Microsoft or an Ely.by account.
use super::{Glint, Panel, open_with_desktop, draw::*};
use crate::{core::{auth, ely}, jobs::{self, Login}};
use eframe::egui::{self, Align, Color32, ColorImage, Rect, TextureOptions, Ui, pos2};

/// What has been typed. Wiped when the window closes.
#[derive(Default)]
pub struct Typed { id: String, name: String, password: String, code: String, code_asked: bool, qr: Option<(String, egui::TextureHandle)> }

fn centred(ui: &Ui, r: Rect, y: f32, s: &str, size: f32, color: Color32) {
    paragraph(ui, at(r.left() + 24., r.top() + y, r.width() - 48., 40.), s, size, color, Align::Center);
}
impl Glint {
    pub fn login_height(&self, k: Panel) -> f32 {
        if k == Panel::Ely { return if self.typed.code_asked { 366. } else { 324. }; }
        if auth::client_id(&self.cfg.client_id).is_none() { return 294.; }
        match &self.login { Login::Waiting(_) => 432., Login::Failed(e) => if auth::help(e).is_some() { 252. } else { 210. }, _ => 160. }
    }
    /// Runs when either window closes.
    pub fn login_closed(&mut self) {
        self.typed = Typed::default();
        self.login = Login::None;
        jobs::cancel_sign_in(&self.shared);
    }
    pub fn start_microsoft(&self) {
        if let Some(id) = auth::client_id(&self.cfg.client_id) { jobs::sign_in(&self.shared, id); }
    }
    fn login_frame(&mut self, ui: &Ui, r: Rect, title: &str) -> impl Fn(f32, f32) -> Rect + use<> {
        text(ui, at(r.left(), r.top() + 16., r.width(), 22.), title, Weight::Semibold.size(16.), white(1.), Align::Center);
        move |y, h| at(r.left() + 24., r.top() + y, r.width() - 48., h)
    }
    pub fn microsoft(&mut self, ui: &mut Ui, r: Rect) {
        let row = self.login_frame(ui, r, "Add Microsoft Account");
        let bottom = row(r.height() - 50., 34.);
        if chip(ui, bottom, "Cancel", false) { return self.show(None); }
        let Some(id) = auth::client_id(&self.cfg.client_id) else {
            centred(ui, r, 48., auth::NEED_ID, 12.5, white(0.8));
            if chip(ui, row(110., 34.), "Get a Client ID", false) { open_with_desktop(auth::GET_ID); }
            if chip(ui, row(152., 34.), "Ask Mojang to Approve It", false) { open_with_desktop(auth::APPROVE_ID); }
            field(ui, row(194., 34.), &mut self.typed.id, "Paste the client ID", false);
            // Only a whole ID counts, so the window doesn't change while someone types.
            if auth::looks_like_id(&self.typed.id) {
                self.cfg.client_id = std::mem::take(&mut self.typed.id).trim().into();
                self.save();
                self.start_microsoft();
            }
            return;
        };
        match self.login.clone() {
            Login::Waiting(code) => {
                let again = jobs::waiting_for_browser(&self.shared);
                if chip(ui, row(52., 40.), if again { "Waiting for Your Browser" } else { "Sign In with Microsoft" }, true) && let Some(page) = jobs::browser_sign_in(&self.shared, &id) { open_with_desktop(page); }
                centred(ui, r, 101., "Or", 13., white(0.7));
                if self.typed.qr.as_ref().is_none_or(|q| q.0 != code.user_code) && let Some((px, side)) = auth::qr(&auth::code_link(&code)) {
                    let t = ui.ctx().load_texture("qr", ColorImage::from_rgba_unmultiplied([side, side], &px), TextureOptions::LINEAR);
                    self.typed.qr = Some((code.user_code.clone(), t));
                }
                let q = at(r.center().x - 80., r.top() + 126., 160., 160.);
                if let Some((_, t)) = &self.typed.qr {
                    ui.painter().add(egui::epaint::RectShape::filled(q, 10, Color32::WHITE).with_texture(t.id(), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.))));
                }
                text(ui, at(r.left() + 24., r.top() + 294., 196., 36.), &code.user_code, Weight::Bold.size(27.), white(1.), Align::Max);
                if chip(ui, at(r.left() + 232., r.top() + 297., 60., 30.), "Copy", false) { ui.ctx().copy_text(code.user_code.clone()); }
                if press(ui, row(336., 34.), "Copy the code and open Microsoft's page").clicked() {
                    ui.ctx().copy_text(code.user_code.clone());
                    if code.verification_uri.starts_with("https://") { open_with_desktop(&code.verification_uri); }
                }
                let page = code.verification_uri.trim_start_matches("https://").trim_start_matches("www.");
                centred(ui, r, 336., &format!("Open {page} or scan the QR code with your phone, and enter the code if it asks."), 12., white(0.75));
            }
            Login::Failed(e) => {
                centred(ui, r, 52., &e, 13., AMBER);
                if chip(ui, row(112., 36.), "Try Again", true) { self.start_microsoft(); }
                if let Some((name, page)) = auth::help(&e) && chip(ui, row(156., 34.), name, false) { open_with_desktop(page); }
            }
            _ => centred(ui, r, 62., "Contacting Microsoft", 14., white(0.75)),
        }
    }
    pub fn ely(&mut self, ui: &mut Ui, r: Rect) {
        if let Login::NeedsCode = self.login { self.typed.code_asked = true; }
        let row = self.login_frame(ui, r, "Add Ely.by Account");
        if chip(ui, row(r.height() - 50., 34.), "Cancel", false) { return self.show(None); }
        let t = &mut self.typed;
        let mut y = 52.;
        let mut enter = false;
        for n in 0..if t.code_asked { 3 } else { 2 } {
            let b = row(y, 34.);
            let res = match n {
                0 => field(ui, b, &mut t.name, "Email or player name", false),
                1 => secret_field(ui, b, &mut t.password, "Password"),
                _ => field(ui, b, &mut t.code, "Two-factor code", false),
            };
            enter |= res.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            y += 42.;
        }
        let (note, color) = match &self.login {
            Login::Failed(e) => (e.as_str(), AMBER),
            Login::NeedsCode => ("This account has two-factor sign-in. Enter the code from your authenticator app.", AMBER),
            _ => ("Your password goes only to Ely.by and isn't saved. You still need to own Minecraft.", white(0.7)),
        };
        centred(ui, r, y + 4., note, 12., color);
        let busy = self.login.is_requesting();
        let go = chip(ui, row(y + 50., 36.), if busy { "Contacting Ely.by" } else { "Sign In" }, true) || enter;
        let t = &self.typed;
        if go && !busy && !t.name.trim().is_empty() && !t.password.is_empty() { jobs::ely_sign_in(&self.shared, t.name.clone(), t.password.clone(), t.code.clone()); }
        if chip(ui, row(y + 94., 34.), "Create an Ely.by Account", false) { open_with_desktop(ely::REGISTER); }
    }
}
