//! Drawing helpers for the Linux window: text, icons, frosted cards and buttons at fixed places.
use eframe::egui::{self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Id, Pos2, Rect, Response, Sense, Stroke, Ui, pos2, vec2};
use egui_phosphor::{bold, fill};

pub const RED: Color32 = Color32::from_rgb(255, 69, 58);
pub const AMBER: Color32 = Color32::from_rgb(255, 179, 77);
pub const BLUE: Color32 = Color32::from_rgb(64, 156, 255);
pub const INK: Color32 = Color32::from_rgb(38, 24, 8);
pub fn white(a: f32) -> Color32 { Color32::from_white_alpha((crate::access::white(a as f64) * 255.) as u8) }
pub fn black(a: f32) -> Color32 { Color32::from_black_alpha((a * 255.) as u8) }
pub fn at(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect::from_min_size(pos2(x, y), vec2(w, h)) }

#[derive(Clone, Copy)]
pub enum Weight { Regular, Medium, Semibold, Bold }
impl Weight {
    pub fn family(self) -> FontFamily {
        FontFamily::Name(match self { Self::Regular => "regular", Self::Medium => "medium", Self::Semibold => "semibold", Self::Bold => "bold" }.into())
    }
    pub fn size(self, s: f32) -> FontId { FontId::new(s, self.family()) }
}

/// The nearest whole pixel. Shapes that start between two pixels look soft on a 1080p screen.
pub fn on_pixel(ui: &Ui, p: Pos2) -> Pos2 { let k = ui.ctx().pixels_per_point(); (p * k).round() / k }

/// One line, cut with an ellipsis if it doesn't fit, centred on the height of `r`.
pub fn text(ui: &Ui, r: Rect, s: &str, font: FontId, color: Color32, align: Align) {
    let mut job = egui::text::LayoutJob::simple_singleline(s.split_whitespace().collect::<Vec<_>>().join(" "), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width());
    let g = ui.painter().layout_job(job);
    let p = Align2([align, Align::Center]).align_size_within_rect(g.size(), r).min;
    ui.painter().galley(p, g, color);
}
/// Wrapped text from the top of `r`. Gives its height.
pub fn paragraph(ui: &Ui, r: Rect, s: &str, size: f32, color: Color32, align: Align) -> f32 {
    let mut job = egui::text::LayoutJob::simple(s.into(), Weight::Regular.size(size), color, r.width());
    job.halign = align;
    let g = ui.painter().layout_job(job);
    let x = if align == Align::Center { r.center().x } else { r.left() };
    let h = g.size().y;
    ui.painter().galley(pos2(x, r.top()), g, color);
    h
}
pub fn width(ui: &Ui, s: &str, font: FontId) -> f32 { ui.painter().layout_no_wrap(s.into(), font, Color32::WHITE).size().x }

#[derive(Clone, Copy, PartialEq)]
pub enum Icon { Play, Down, Close, Puzzle, Gear, Dots, Trash, Check, Person, Minus, Search, Folder, Refresh, Up, Wait, Game, Warn, Import, Access, Heart, Shirt, Drive }
pub fn icon(ui: &Ui, centre: Pos2, i: Icon, size: f32, color: Color32) {
    let (family, s) = match i {
        Icon::Play => ("fill", fill::PLAY), Icon::Puzzle => ("fill", fill::PUZZLE_PIECE), Icon::Gear => ("fill", fill::GEAR_SIX),
        Icon::Heart => ("fill", fill::HEART), Icon::Shirt => ("fill", fill::T_SHIRT), Icon::Drive => ("fill", fill::HARD_DRIVE),
        Icon::Access => ("fill", fill::PERSON_ARMS_SPREAD),
        Icon::Person => ("fill", fill::USER), Icon::Game => ("fill", fill::GAME_CONTROLLER), Icon::Warn => ("fill", fill::WARNING_CIRCLE),
        Icon::Wait => ("fill", fill::HOURGLASS), Icon::Down => ("strong", bold::ARROW_DOWN), Icon::Close => ("strong", bold::X),
        Icon::Dots => ("strong", bold::DOTS_THREE), Icon::Trash => ("strong", bold::TRASH), Icon::Check => ("strong", bold::CHECK),
        Icon::Minus => ("strong", bold::MINUS_CIRCLE), Icon::Search => ("strong", bold::MAGNIFYING_GLASS), Icon::Folder => ("strong", bold::FOLDER),
        Icon::Refresh => ("strong", bold::ARROW_CLOCKWISE), Icon::Up => ("strong", bold::CARET_UP), Icon::Import => ("strong", bold::DOWNLOAD_SIMPLE),
    };
    let g = ui.painter().layout_no_wrap(s.into(), FontId::new(size, FontFamily::Name(family.into())), color);
    // Centre the drawn shape, not the line it sits on.
    let ink = g.mesh_bounds;
    ui.painter().galley(on_pixel(ui, centre - ink.center().to_vec2()), g, color);
}

/// A clickable area with a name for screen readers. Areas added later lie on top.
pub fn press(ui: &Ui, r: Rect, name: &str) -> Response { press_as(ui, r, ("press", name), name) }
/// `press` with its own id, for a button that shares its name with one behind it.
pub fn press_as(ui: &Ui, r: Rect, id: (&str, &str), name: &str) -> Response {
    let res = ui.interact(r, Id::unique(id), Sense::click());
    res.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if res.has_focus() { ui.painter().rect_stroke(r.expand(1.), 10, Stroke::new(2.5, Color32::WHITE), egui::StrokeKind::Outside); }
    if res.hovered() { res.on_hover_cursor(egui::CursorIcon::PointingHand) } else { res }
}
fn dim(r: &Response) -> f32 { if r.is_pointer_button_down_on() { 0.6 } else { 1. } }

/// A box to tick at `p`. All of `row` takes the click. Gives whether it was clicked.
pub fn tick_box(ui: &Ui, p: Pos2, row: Rect, name: &str, on: bool) -> bool {
    let res = press_as(ui, row, ("tick", name), name);
    res.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, name));
    let b = Rect::from_min_size(p, vec2(22., 22.));
    ui.painter().rect_filled(b, 6, if on { AMBER } else { white(0.16) });
    if on { icon(ui, b.center(), Icon::Check, 14., INK); }
    res.clicked()
}
/// The edge that see-through panels don't need, for higher contrast.
pub fn outline(ui: &Ui, r: Rect, radius: u8) {
    if crate::access::contrast() { ui.painter().rect_stroke(r, radius, Stroke::new(1., Color32::from_gray(150)), egui::StrokeKind::Inside); }
}
pub fn card(ui: &Ui, r: Rect) { ui.painter().rect_filled(r, 12, white(0.09)); }
pub fn hairline(ui: &Ui, x: f32, y: f32, w: f32) { ui.painter().rect_filled(at(x, y, w, 0.75), 0, white(0.13)); }

pub fn chip(ui: &Ui, r: Rect, label: &str, main: bool) -> bool {
    let res = press(ui, r, label);
    let k = dim(&res);
    ui.painter().rect_filled(r, 10, if main { AMBER.gamma_multiply(k) } else { white(0.16 * k) });
    text(ui, r, label, Weight::Semibold.size(13.5), if main { INK } else { white(k) }, Align::Center);
    res.clicked()
}
/// The App Store's capsule button.
pub fn get(ui: &Ui, r: Rect, label: &str, name: &str) -> bool {
    let res = press(ui, r, name);
    ui.painter().rect_filled(r, CornerRadius::same(14), Color32::from_rgba_unmultiplied(118, 118, 128, 92));
    text(ui, r, label, Weight::Bold.size(13.5), AMBER.gamma_multiply(dim(&res)), Align::Center);
    res.clicked()
}
pub fn icon_button(ui: &Ui, centre: Pos2, i: Icon, size: f32, color: Color32, name: &str) -> Response {
    let res = press(ui, Rect::from_center_size(centre, vec2(36., 36.)), name);
    icon(ui, centre, i, size, color.gamma_multiply(dim(&res)));
    res
}
/// An iOS switch, 51 by 31, with its left edge at `p`. Click it or slide its knob.
/// Gives true when it should change.
pub fn toggle(ui: &Ui, p: Pos2, name: &str, on: bool) -> bool {
    let r = Rect::from_min_size(on_pixel(ui, p), vec2(51., 31.));
    let res = ui.interact(r, Id::unique(("switch", name)), Sense::click_and_drag());
    res.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, name));
    let rest = if on { 1. } else { 0. };
    let moved_id = res.id.with("moved");
    // Measured from where the button went down, so the knob stays under the mouse.
    let travel = ui.input(|i| Some(i.pointer.interact_pos()?.x - i.pointer.press_origin()?.x));
    let moved: f32 = travel.filter(|_| res.dragged()).or(ui.data(|d| d.get_temp(moved_id))).unwrap_or(0.);
    let held = (rest + moved / 20.).clamp(0., 1.);
    let let_go = res.drag_stopped();
    // Holding still and letting go counts as a click, as it does on the Mac.
    let slid = let_go && (moved.abs() < 3. || (held > 0.5) != on);
    ui.data_mut(|d| if res.dragged() && !let_go { d.insert_temp(moved_id, moved); } else { d.remove::<f32>(moved_id) });
    let t = if res.dragged() && !let_go { ui.ctx().animate_value_with_time(res.id, held, 0.) } else { ui.ctx().animate_value_with_time(res.id, rest, 0.2) };
    let green = Color32::from_rgb(48, 209, 88);
    ui.painter().rect_filled(r, 16, egui::lerp(egui::Rgba::from(white(0.18))..=egui::Rgba::from(green), t));
    ui.painter().circle_filled(pos2(egui::lerp(r.left() + 15.5..=r.right() - 15.5, t), r.center().y), 13.5, Color32::WHITE);
    res.clicked() || slid
}
pub fn segmented(ui: &Ui, r: Rect, names: &[&str], on: usize) -> Option<usize> {
    ui.painter().rect_filled(r, 9, black(0.28));
    let w = r.width() / names.len() as f32;
    let mut picked = None;
    for (i, n) in names.iter().enumerate() {
        let part = at(r.left() + i as f32 * w, r.top(), w, r.height());
        // Reaches a little past the drawn control, so a near miss still counts.
        if press(ui, part.expand2(vec2(0., 6.)), n).clicked() { picked = Some(i); }
        if i == on { ui.painter().rect_filled(part.shrink(2.), 7, white(0.22)); }
        text(ui, part, n, (if i == on { Weight::Semibold } else { Weight::Medium }).size(13.), white(1.), Align::Center);
    }
    picked
}
pub fn field(ui: &mut Ui, r: Rect, value: &mut String, hint: &str, search: bool) -> Response { field_named(ui, hint, r, value, hint, search) }
/// For a field whose hint changes while it is in use.
/// A field that shows dots.
pub fn secret_field(ui: &mut Ui, r: Rect, value: &mut String, hint: &str) -> Response { build_field(ui, hint, r, value, hint, false, true) }
pub fn field_named(ui: &mut Ui, name: &str, r: Rect, value: &mut String, hint: &str, search: bool) -> Response { build_field(ui, name, r, value, hint, search, false) }
fn build_field(ui: &mut Ui, name: &str, r: Rect, value: &mut String, hint: &str, search: bool, secret: bool) -> Response {
    ui.painter().rect_filled(r, 10, black(0.26));
    outline(ui, r, 10);
    if search { icon(ui, pos2(r.left() + 18., r.center().y), Icon::Search, 14., white(0.6)); }
    let inner = Rect::from_min_max(pos2(r.left() + if search { 32. } else { 12. }, r.top()), pos2(r.right() - 10., r.bottom()));
    let edit = egui::TextEdit::singleline(value)
        .password(secret)
        .id(Id::unique(("field", name)))
        .hint_text(egui::RichText::new(hint).color(white(0.55)).font(Weight::Regular.size(14.)))
        .font(Weight::Regular.size(14.)).text_color(Color32::WHITE)
        .frame(egui::Frame::NONE).margin(egui::Margin::ZERO).align(Align2::LEFT_CENTER)
        .desired_width(inner.width()).min_size(inner.size());
    ui.put(inner, edit)
}
/// A scrolling list inside `r`. `body` draws from the given top-left corner.
pub fn scroll(ui: &mut Ui, r: Rect, name: &str, height: f32, body: impl FnOnce(&mut Ui, Pos2)) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(r).id_salt(name), |ui| {
        ui.set_clip_rect(r.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt(name).max_height(r.height()).auto_shrink([false, false]).show(ui, |ui| {
            let (area, _) = ui.allocate_exact_size(vec2(r.width(), height.max(1.)), Sense::hover());
            body(ui, area.min);
        });
    });
}
