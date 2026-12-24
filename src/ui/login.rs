//! The windows that add a Microsoft or an Ely.by account.
use super::{Panel, app, panels::{Open, open_url, to_browser}, widgets::*};
use crate::{core::{auth, ely}, jobs::{self, Login}};
use objc2::rc::Retained;
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::{Cell, RefCell};

const W: f64 = 340.;
thread_local! {
    /// Name, password and two-factor code, kept while the window is rebuilt and wiped when it closes.
    static TYPED: RefCell<[String; 3]> = const { RefCell::new([String::new(), String::new(), String::new()]) };
    static CODE_ASKED: Cell<bool> = const { Cell::new(false) };
}
fn white(a: f64) -> Retained<NSColor> { rgba(1., 1., 1., a) }
fn centred(c: &NSView, y: f64, h: f64, text: &str, size: f64, color: &NSColor) {
    paragraph(c, rect(24., y, W - 48., h), text, size, color).setAlignment(NSTextAlignment::Center);
}
fn window(kind: Panel, title: &str, h: f64) -> (Open, Retained<Flipped>) {
    let (view, c) = frosted(rect(0., 0., W, h), 20.);
    fill(&c, &rgba(0.09, 0.09, 0.10, 0.45), 0.);
    label(&c, rect(0., 16., W, 22.), title, &font(16., semibold()), &white(1.)).setAlignment(NSTextAlignment::Center);
    chip(&c, rect(24., h - 50., W - 48., 34.), "Cancel", false, || app().show(None));
    (Open { kind, view, _handlers: vec![] }, c)
}
/// Runs when either window closes.
pub fn closed() {
    TYPED.take();
    CODE_ASKED.set(false);
    jobs::cancel_sign_in(&app().shared);
}

pub fn microsoft() -> Open {
    let title = "Add Microsoft Account";
    let Some(id) = auth::client_id(&app().cfg.borrow().client_id) else {
        let (o, c) = window(Panel::Microsoft, title, 294.);
        centred(&c, 48., 52., auth::NEED_ID, 12.5, &white(0.8));
        chip(&c, rect(24., 110., W - 48., 34.), "Get a Client ID", false, || open_url(auth::GET_ID));
        chip(&c, rect(24., 152., W - 48., 34.), "Ask Mojang to Approve It", false, || open_url(auth::APPROVE_ID));
        let f = field(&c, rect(24., 194., W - 48., 34.), "Paste the client ID", false);
        let typed = f.clone();
        // Only a whole ID counts, so the window doesn't change while someone types.
        f.on_type(move || {
            let s = typed.stringValue().to_string();
            if auth::looks_like_id(&s) { app().cfg.borrow_mut().client_id = s.trim().into(); app().save(); app().show(Some(Panel::Microsoft)); }
        });
        return o;
    };
    let login = app().shared.lock().unwrap().login.clone();
    match login {
        Login::Waiting(code) => {
            let (o, c) = window(Panel::Microsoft, title, 432.);
            let again = jobs::waiting_for_browser(&app().shared);
            chip(&c, rect(24., 52., W - 48., 40.), if again { "Waiting for Your Browser" } else { "Sign In with Microsoft" }, true, move || {
                if let Some(page) = jobs::browser_sign_in(&app().shared, &id) { open_url(&page); }
            });
            centred(&c, 101., 18., "Or", 13., &white(0.7));
            if let Some((px, side)) = auth::qr(&auth::code_link(&code)) {
                let q = flipped(rect((W - 160.) / 2., 126., 160., 160.));
                fill(&q, &rgba(1., 1., 1., 1.), 10.);
                if let (Some(l), Some(i)) = (q.layer(), image(&px, side, side)) { l.setMasksToBounds(true); show(&l, &i); }
                c.addSubview(&q);
            }
            let l = label(&c, rect(24., 294., 196., 36.), &code.user_code, &NSFont::monospacedSystemFontOfSize_weight(27., semibold()), &white(1.));
            l.setAlignment(NSTextAlignment::Right);
            l.setSelectable(true);
            let text = code.user_code.clone();
            chip(&c, rect(232., 297., 60., 30.), "Copy", false, move || copy(&text));
            let link = flipped(rect(24., 336., W - 48., 34.));
            paragraph(&link, rect(0., 0., W - 48., 34.), &help_line(&code.verification_uri), 12., &white(0.75)).setAlignment(NSTextAlignment::Center);
            let (text, page) = (code.user_code.clone(), code.verification_uri.clone());
            press(&link, "Copy the code and open Microsoft's page", move || to_browser(&text, &page));
            c.addSubview(&link);
            o
        }
        Login::Failed(e) => {
            let help = auth::help(&e);
            let (o, c) = window(Panel::Microsoft, title, if help.is_some() { 252. } else { 210. });
            centred(&c, 52., 52., &e, 13., &amber());
            chip(&c, rect(24., 112., W - 48., 36.), "Try Again", true, move || jobs::sign_in(&app().shared, id.clone()));
            if let Some((name, page)) = help { chip(&c, rect(24., 156., W - 48., 34.), name, false, move || open_url(page)); }
            o
        }
        _ => {
            let (o, c) = window(Panel::Microsoft, title, 160.);
            centred(&c, 62., 20., "Contacting Microsoft", 14., &white(0.75));
            o
        }
    }
}
/// Names the page without its https:// and www.
pub fn help_line(page: &str) -> String {
    let page = page.trim_start_matches("https://").trim_start_matches("www.");
    format!("Open {page} or scan the QR code with your phone, and enter the code if it asks.")
}

fn send() {
    let [name, password, code] = TYPED.with_borrow(|t| t.clone());
    if name.trim().is_empty() || password.is_empty() || app().shared.lock().unwrap().login.is_requesting() { return; }
    // Otherwise the window would wait for the typing to end before it shows anything.
    app().stop_typing();
    jobs::ely_sign_in(&app().shared, name, password, code);
}
pub fn ely() -> Open {
    let login = app().shared.lock().unwrap().login.clone();
    if let Login::NeedsCode = login { CODE_ASKED.set(true); }
    let asked = CODE_ASKED.get();
    let note = match &login {
        Login::Failed(e) => e.as_str(),
        Login::NeedsCode => "This account has two-factor sign-in. Enter the code from your authenticator app.",
        _ => "Your password goes only to Ely.by and isn't saved. You still need to own Minecraft.",
    };
    let warn = matches!(login, Login::Failed(_) | Login::NeedsCode);
    let extra = if asked { 42. } else { 0. };
    let (mut o, c) = window(Panel::Ely, "Add Ely.by Account", 324. + extra);
    let typed = TYPED.with_borrow(|t| t.clone());
    let mut y = 52.;
    for (n, hint) in ["Email or player name", "Password", "Two-factor code"].into_iter().enumerate().take(if asked { 3 } else { 2 }) {
        let f = if n == 1 { secret_field(&c, rect(24., y, W - 48., 34.), hint) } else { field(&c, rect(24., y, W - 48., 34.), hint, false) };
        f.setStringValue(&NSString::from_str(&typed[n]));
        let g = f.clone();
        f.on_type(move || TYPED.with_borrow_mut(|t| t[n] = g.stringValue().to_string()));
        o._handlers.push(on_change(&f, |_| send()));
        y += 42.;
    }
    centred(&c, y + 4., 34., note, 12., &*if warn { amber() } else { white(0.7) });
    let busy = login.is_requesting();
    chip(&c, rect(24., y + 50., W - 48., 36.), if busy { "Contacting Ely.by" } else { "Sign In" }, true, send);
    chip(&c, rect(24., y + 94., W - 48., 34.), "Create an Ely.by Account", false, || open_url(ely::REGISTER));
    o
}
