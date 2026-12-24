//! Thin helpers over AppKit, so the panels read like layouts.
use crate::access;
use block2::RcBlock;
use objc2::{DefinedClass, Message, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, runtime::AnyObject, sel};
use objc2_app_kit::*;
use objc2_core_foundation::{CFData, CGFloat, CGPoint, CGRect, CGSize, CFRetained};
use objc2_core_graphics::*;
use objc2_foundation::*;
use objc2_quartz_core::*;

pub fn mtm() -> MainThreadMarker { MainThreadMarker::new().expect("interface code runs on the main thread") }
pub fn rect(x: CGFloat, y: CGFloat, w: CGFloat, h: CGFloat) -> CGRect { CGRect::new(CGPoint::new(x, y), CGSize::new(w, h)) }
pub fn rgba(r: f64, g: f64, b: f64, a: f64) -> Retained<NSColor> {
    let a = if (r, g, b) == (1., 1., 1.) { access::white(a) } else if access::contrast() && r > 0. && r < 0.2 && a > 0.3 { 1. } else { a };
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, a)
}
pub fn amber() -> Retained<NSColor> { rgba(1.0, 0.70, 0.30, 1.0) }
pub fn ink() -> Retained<NSColor> { rgba(0.17, 0.09, 0.02, 1.0) }

type Callback = Box<dyn Fn()>;

// Top-left origin, like every layout tool people draw in.
define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlintBox"]
    pub struct Flipped;
    impl Flipped {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool { true }
    }
);
pub fn flipped(frame: CGRect) -> Retained<Flipped> {
    let this = Flipped::alloc(mtm()).set_ivars(());
    unsafe { msg_send![super(this), initWithFrame: frame] }
}

/// Gets how far the mouse has moved sideways, and whether it was let go.
type Slide = Box<dyn Fn(f64, bool)>;
pub struct PressIvars { action: Callback, slide: std::cell::OnceCell<Slide> }
define_class!(
    // An invisible button over some content, which dims while pressed as iOS buttons do.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlintPress"]
    #[ivars = PressIvars]
    pub struct Press;
    impl Press {
        #[unsafe(method(fire:))]
        fn fire(&self, _: Option<&AnyObject>) { (self.ivars().action)() }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, e: &NSEvent) {
            // A refresh can take this button off screen while it is still being held.
            let _alive = self.retain();
            if let Some(slide) = self.ivars().slide.get() { return self.track_slide(e.locationInWindow().x, slide); }
            let under = unsafe { self.superview() }.filter(|_| self.isEnabled());
            if let Some(v) = &under { v.setAlphaValue(0.55); }
            let _: () = unsafe { msg_send![super(self), mouseDown: e] };
            if let Some(v) = &under { animate(0.25, || v.animator_alpha(1.0)); }
        }
        #[unsafe(method(acceptsFirstMouse:))]
        fn first_mouse(&self, _: Option<&NSEvent>) -> bool { true }
    }
);
impl Press {
    /// Follows the mouse until it is let go. Moving under 3 points counts as a click.
    fn track_slide(&self, from: f64, slide: &Slide) {
        let Some(window) = self.window() else { return };
        let mut moved = false;
        while let Some(e) = window.nextEventMatchingMask(NSEventMask::LeftMouseDragged | NSEventMask::LeftMouseUp) {
            let dx = e.locationInWindow().x - from;
            let done = e.r#type() == NSEventType::LeftMouseUp;
            moved |= dx.abs() >= 3.;
            if moved { slide(dx, done); } else if done { (self.ivars().action)(); }
            if done { break; }
        }
    }
}
/// Covers `parent` with a click target that VoiceOver and the keyboard can use too.
pub fn press(parent: &NSView, label: &str, action: impl Fn() + 'static) -> Retained<Press> {
    let this = Press::alloc(mtm()).set_ivars(PressIvars { action: Box::new(action), slide: Default::default() });
    let b: Retained<Press> = unsafe { msg_send![super(this), initWithFrame: parent.bounds()] };
    b.setBordered(false);
    b.setTransparent(true);
    b.setTitle(&NSString::from_str(label));
    b.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
    unsafe { b.setTarget(Some(&b)); b.setAction(Some(sel!(fire:))); }
    b.setAccessibilityLabel(Some(&NSString::from_str(label)));
    parent.addSubview(&b);
    b
}

/// Tells VoiceOver that a button is a tab or switch, and whether it is on. AppKit's own radio and
/// checkbox button types aren't used, because they take mouse clicks on only part of their area.
pub fn announce(p: &Press, role: &NSAccessibilityRole, on: bool) {
    p.setAccessibilityRole(Some(role));
    unsafe { p.setAccessibilityValue(Some(&NSNumber::new_i32(on as i32))); }
}

pub struct HandlerIvars { action: Box<dyn Fn(&NSControl)> }
define_class!(
    // Lets a closure be the target of a slider, switch or text field.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlintHandler"]
    #[ivars = HandlerIvars]
    pub struct Handler;
    impl Handler {
        #[unsafe(method(fire:))]
        fn fire(&self, sender: &NSControl) { (self.ivars().action)(sender) }
    }
);
/// Controls hold their target weakly, so the caller keeps the returned handler alive.
pub fn on_change(c: &NSControl, action: impl Fn(&NSControl) + 'static) -> Retained<Handler> {
    let this = Handler::alloc(mtm()).set_ivars(HandlerIvars { action: Box::new(action) });
    let h: Retained<Handler> = unsafe { msg_send![super(this), init] };
    unsafe { c.setTarget(Some(&h)); c.setAction(Some(sel!(fire:))); }
    h
}

pub trait Animated { fn animator_frame(&self, f: CGRect); fn animator_alpha(&self, a: f64); }
impl Animated for NSView {
    fn animator_frame(&self, f: CGRect) { unsafe { let a: Retained<NSView> = msg_send![self, animator]; a.setFrame(f); } }
    fn animator_alpha(&self, v: f64) { unsafe { let a: Retained<NSView> = msg_send![self, animator]; a.setAlphaValue(v); } }
}
pub fn reduce_motion() -> bool { access::calm() }
/// iOS-style settle: quick start, long soft landing.
pub fn animate(seconds: f64, f: impl Fn()) { animate_then(seconds, f, || {}) }
pub fn animate_then(seconds: f64, f: impl Fn(), done: impl Fn() + 'static) {
    let block = RcBlock::new(|ctx: std::ptr::NonNull<NSAnimationContext>| {
        let ctx = unsafe { ctx.as_ref() };
        ctx.setDuration(if reduce_motion() { 0.0 } else { seconds });
        ctx.setTimingFunction(Some(&CAMediaTimingFunction::functionWithControlPoints(0.2, 0.9, 0.25, 1.0)));
        f();
    });
    let done = RcBlock::new(done);
    NSAnimationContext::runAnimationGroup_completionHandler(&block, Some(&done));
}

thread_local!(static FROSTED: std::cell::RefCell<Vec<objc2::rc::Weak<Flipped>>> = const { std::cell::RefCell::new(vec![]) });
fn solid(v: &NSView) {
    fill(v, &rgba(0.11, 0.11, 0.12, if access::contrast() { 1. } else { 0. }), 0.);
    // The blur around it has the round corners, so the edge goes there.
    if let Some(l) = unsafe { v.superview() }.and_then(|s| s.layer()) {
        l.setBorderWidth(if access::contrast() { 1. } else { 0. });
        l.setBorderColor(Some(&rgba(0.6, 0.6, 0.6, 1.).CGColor()));
    }
}
/// Makes every bar solid or see-through again after the contrast changed. Panels are built anew.
pub fn restyle() { FROSTED.with(|f| for v in f.borrow().iter().filter_map(|w| w.load()) { solid(&v); }); }

/// Frosted blur, the iOS 16 to 18 background for bars and sheets.
pub fn frosted(frame: CGRect, radius: CGFloat) -> (Retained<NSVisualEffectView>, Retained<Flipped>) {
    let v = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm()), frame);
    v.setMaterial(NSVisualEffectMaterial::HUDWindow);
    v.setBlendingMode(NSVisualEffectBlendingMode::WithinWindow);
    v.setState(NSVisualEffectState::Active);
    v.setWantsLayer(true);
    if let Some(l) = v.layer() {
        l.setCornerRadius(radius);
        l.setCornerCurve(unsafe { kCACornerCurveContinuous });
        l.setMasksToBounds(true);
    }
    let content = flipped(rect(0., 0., frame.size.width, frame.size.height));
    content.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
    v.addSubview(&content);
    solid(&content);
    FROSTED.with(|f| { let mut f = f.borrow_mut(); f.retain(|w| w.load().is_some()); f.push(objc2::rc::Weak::from_retained(&content)); });
    (v, content)
}

pub fn green() -> Retained<NSColor> { rgba(0.188, 0.820, 0.345, 1.0) }
pub fn red() -> Retained<NSColor> { rgba(1.0, 0.271, 0.227, 1.0) }
fn track(on: bool) -> Retained<NSColor> { if on { green() } else { rgba(0.47, 0.47, 0.50, 0.42) } }
fn knob(v: &NSView, radius: CGFloat) {
    fill(v, &rgba(1., 1., 1., 1.), radius);
    if let Some(l) = v.layer() {
        l.setShadowOpacity(0.22);
        l.setShadowRadius(3.);
        l.setShadowOffset(CGSize::new(0., 2.));
    }
}
/// The 51 by 31 point switch.
pub fn toggle(parent: &NSView, x: CGFloat, y: CGFloat, title: &str, on: bool, action: impl Fn(bool) + 'static) -> Retained<Press> {
    let v = flipped(rect(x, y, 51., 31.));
    fill(&v, &track(on), 15.5);
    let k = flipped(rect(if on { 22. } else { 2. }, 2., 27., 27.));
    knob(&k, 13.5);
    v.addSubview(&k);
    parent.addSubview(&v);
    let state = std::rc::Rc::new(std::cell::Cell::new(on));
    let me = std::rc::Rc::new(std::cell::RefCell::new(objc2::rc::Weak::<Press>::default()));
    let (bar, s, b, thumb) = (v.clone(), state.clone(), me.clone(), k.clone());
    let set = std::rc::Rc::new(move |on: bool| {
        fill(&bar, &track(on), 15.5);
        animate(0.22, || thumb.animator_frame(rect(if on { 22. } else { 2. }, 2., 27., 27.)));
        if s.replace(on) == on { return; }
        if let Some(b) = b.borrow().load() { announce(&b, unsafe { NSAccessibilityCheckBoxRole }, on); }
        action(on);
    });
    let (flip, s) = (set.clone(), state.clone());
    let p = press(&v, title, move || flip(!s.get()));
    *me.borrow_mut() = objc2::rc::Weak::from_retained(&p);
    let bar = v.clone();
    let _ = p.ivars().slide.set(Box::new(move |dx, done| {
        let x = (if state.get() { 22. } else { 2. } + dx).clamp(2., 22.);
        let on = x > 12.;
        if done { return set(on); }
        k.setFrame(rect(x, 2., 27., 27.));
        fill(&bar, &track(on), 15.5);
    }));
    announce(&p, unsafe { NSAccessibilityCheckBoxRole }, on);
    p
}

define_class!(
    // The thin track and round white thumb iOS used until version 26.
    #[unsafe(super(NSSliderCell))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlintSliderCell"]
    struct SliderCell;
    impl SliderCell {
        #[unsafe(method(drawBarInside:flipped:))]
        fn bar(&self, r: NSRect, _: bool) {
            let y = r.origin.y + r.size.height / 2. - 2.;
            let round = |w: f64, c: &NSColor| { c.setFill(); NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect(r.origin.x, y, w, 4.), 2., 2.).fill(); };
            round(r.size.width, &rgba(0.47, 0.47, 0.50, 0.5));
            let part = (self.doubleValue() - self.minValue()) / (self.maxValue() - self.minValue());
            round((r.size.width * part).max(4.), &amber());
        }
        #[unsafe(method(drawKnob:))]
        fn thumb(&self, r: NSRect) {
            let d = 20.;
            let c = rect(r.origin.x + (r.size.width - d) / 2., r.origin.y + (r.size.height - d) / 2., d, d);
            rgba(0., 0., 0., 0.18).setFill();
            NSBezierPath::bezierPathWithOvalInRect(rect(c.origin.x - 0.5, c.origin.y + 0.5, d + 1., d + 1.)).fill();
            rgba(1., 1., 1., 1.).setFill();
            NSBezierPath::bezierPathWithOvalInRect(c).fill();
        }
    }
);
pub fn slider(frame: CGRect) -> Retained<NSSlider> {
    let s = NSSlider::new(mtm());
    let cell: Retained<SliderCell> = unsafe { msg_send![super(SliderCell::alloc(mtm()).set_ivars(())), init] };
    s.setCell(Some(&cell));
    s.setFrame(frame);
    s
}

pub fn segmented(parent: &NSView, frame: CGRect, names: &[&str], chosen: usize, pick: impl Fn(usize) + Clone + 'static) {
    let v = flipped(frame);
    fill(&v, &rgba(0.46, 0.46, 0.50, 0.30), 9.);
    parent.addSubview(&v);
    let w = (frame.size.width - 4.) / names.len() as f64;
    for (i, n) in names.iter().enumerate() {
        let part = flipped(rect(2. + w * i as f64, 2., w, frame.size.height - 4.));
        if i == chosen { fill(&part, &rgba(0.39, 0.39, 0.42, 0.95), 7.); }
        let l = label(&part, rect(0., (frame.size.height - 21.) / 2., w, 17.), n, &font(13., if i == chosen { semibold() } else { medium() }), &rgba(1., 1., 1., 1.));
        l.setAlignment(NSTextAlignment::Center);
        let pick = pick.clone();
        v.addSubview(&part);
        // Reaches a little past the drawn control, so a near miss still counts.
        let target = flipped(rect(frame.origin.x + 2. + w * i as f64, frame.origin.y - 6., w, frame.size.height + 12.));
        parent.addSubview(&target);
        let p = press(&target, n, move || pick(i));
        announce(&p, unsafe { NSAccessibilityRadioButtonRole }, i == chosen);
    }
}

pub struct FieldIvars { changed: std::cell::RefCell<Option<Callback>> }
define_class!(
    #[unsafe(super(NSTextField))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlintField"]
    #[ivars = FieldIvars]
    pub struct Field;
    impl Field {
        #[unsafe(method(textDidChange:))]
        fn did_change(&self, n: &NSNotification) {
            let _: () = unsafe { msg_send![super(self), textDidChange: n] };
            if let Some(f) = &*self.ivars().changed.borrow() { f(); }
        }
    }
);
impl Field { pub fn on_type(&self, f: impl Fn() + 'static) { *self.ivars().changed.borrow_mut() = Some(Box::new(f)); } }
/// A filled, borderless text field, with a magnifying glass when it searches.
pub fn field(parent: &NSView, frame: CGRect, hint: &str, search: bool) -> Retained<Field> { build_field(parent, frame, hint, search, false) }
/// A field that shows dots.
pub fn secret_field(parent: &NSView, frame: CGRect, hint: &str) -> Retained<Field> { build_field(parent, frame, hint, false, true) }
fn build_field(parent: &NSView, frame: CGRect, hint: &str, search: bool, secret: bool) -> Retained<Field> {
    let v = flipped(frame);
    fill(&v, &rgba(0.46, 0.46, 0.50, 0.30), 10.);
    let left = if search { 30. } else { 10. };
    if search { icon(&v, rect(4., 0., 26., frame.size.height), "magnifyingglass", 13., &rgba(1., 1., 1., 0.6)); }
    let this = Field::alloc(mtm()).set_ivars(FieldIvars { changed: Default::default() });
    let f: Retained<Field> = unsafe { msg_send![super(this), initWithFrame: rect(left, (frame.size.height - 20.) / 2., frame.size.width - left - 8., 20.)] };
    if secret {
        f.setCell(Some(&NSSecureTextFieldCell::new(mtm())));
        f.setEditable(true);
        f.setSelectable(true);
    }
    f.setBezeled(false);
    f.setBordered(false);
    f.setDrawsBackground(false);
    f.setFocusRingType(NSFocusRingType::None);
    f.setFont(Some(&font(14., regular())));
    f.setTextColor(Some(&rgba(1., 1., 1., 1.)));
    f.setPlaceholderString(Some(&NSString::from_str(hint)));
    f.setAccessibilityLabel(Some(&NSString::from_str(hint)));
    if let Some(c) = f.cell() { c.setSendsActionOnEndEditing(false); c.setScrollable(true); }
    v.addSubview(&f);
    parent.addSubview(&v);
    f
}
pub fn copy(text: &str) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
}
/// A vertical scroller over a hand-built column of rows.
pub fn scroller(frame: CGRect, doc: &NSView) -> Retained<NSScrollView> {
    let s = NSScrollView::initWithFrame(NSScrollView::alloc(mtm()), frame);
    s.setDrawsBackground(false);
    s.setHasVerticalScroller(true);
    s.setAutohidesScrollers(true);
    s.setScrollerStyle(NSScrollerStyle::Overlay);
    s.setDocumentView(Some(doc));
    s
}
/// A picture file with App Store corners, or a puzzle piece until it arrives.
pub fn picture(parent: &NSView, frame: CGRect, img: Option<&NSImage>) {
    let v = flipped(frame);
    fill(&v, &rgba(0.46, 0.46, 0.50, 0.35), frame.size.width * 0.225);
    match (img, v.layer()) {
        (Some(i), Some(l)) => { unsafe { l.setContents(Some(i)); l.setContentsGravity(kCAGravityResizeAspectFill); } l.setMasksToBounds(true); }
        _ => { icon(&v, rect(0., 0., frame.size.width, frame.size.height), "puzzlepiece.extension.fill", 18., &rgba(1., 1., 1., 0.5)); }
    }
    parent.addSubview(&v);
}

pub fn font(size: CGFloat, weight: NSFontWeight) -> Retained<NSFont> { NSFont::systemFontOfSize_weight(size, weight) }
pub fn rounded(size: CGFloat, weight: NSFontWeight) -> Retained<NSFont> {
    let f = font(size, weight);
    f.fontDescriptor()
        .fontDescriptorWithDesign(unsafe { NSFontDescriptorSystemDesignRounded })
        .and_then(|d| NSFont::fontWithDescriptor_size(&d, size))
        .unwrap_or(f)
}
pub fn regular() -> NSFontWeight { unsafe { NSFontWeightRegular } }
pub fn medium() -> NSFontWeight { unsafe { NSFontWeightMedium } }
pub fn semibold() -> NSFontWeight { unsafe { NSFontWeightSemibold } }
pub fn bold() -> NSFontWeight { unsafe { NSFontWeightBold } }

pub fn label(parent: &NSView, frame: CGRect, text: &str, font: &NSFont, color: &NSColor) -> Retained<NSTextField> {
    let l = NSTextField::labelWithString(&NSString::from_str(text), mtm());
    l.setFont(Some(font));
    l.setTextColor(Some(color));
    l.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    l.setFrame(frame);
    parent.addSubview(&l);
    l
}
/// Wraps onto as many lines as `frame` has room for.
pub fn paragraph(parent: &NSView, frame: CGRect, text: &str, size: CGFloat, color: &NSColor) -> Retained<NSTextField> {
    let l = label(parent, frame, text, &font(size, regular()), color);
    l.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
    l.setMaximumNumberOfLines(0);
    l
}
pub fn set_text(l: &NSTextField, s: &str) {
    if l.stringValue().to_string() != s { l.setStringValue(&NSString::from_str(s)); }
}

pub fn symbol(name: &str, size: CGFloat, weight: NSFontWeight) -> Option<Retained<NSImage>> {
    let i = NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)?;
    i.imageWithSymbolConfiguration(&NSImageSymbolConfiguration::configurationWithPointSize_weight(size, weight))
}
pub fn icon(parent: &NSView, frame: CGRect, name: &str, size: CGFloat, color: &NSColor) -> Retained<NSImageView> {
    let v = NSImageView::initWithFrame(NSImageView::alloc(mtm()), frame);
    v.setImage(symbol(name, size, semibold()).as_deref());
    v.setContentTintColor(Some(color));
    v.setImageScaling(NSImageScaling::ScaleNone);
    parent.addSubview(&v);
    v
}

pub fn image(px: &[u8], w: usize, h: usize) -> Option<CFRetained<CGImage>> {
    let data = CFData::from_bytes(px);
    let provider = CGDataProvider::with_cf_data(Some(&data))?;
    let space = unsafe { CGColorSpace::with_name(Some(kCGColorSpaceSRGB)) }?;
    let info = CGBitmapInfo(CGImageAlphaInfo::PremultipliedLast.0);
    unsafe { CGImage::new(w, h, 8, 32, w * 4, Some(&space), info, Some(&provider), std::ptr::null(), false, CGColorRenderingIntent::RenderingIntentDefault) }
}
pub fn show(layer: &CALayer, img: &CGImage) {
    let obj: &AnyObject = img.as_ref();
    // Swapping frames must not cross-fade.
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    unsafe { layer.setContents(Some(obj)) };
    CATransaction::commit();
}
/// A pixel-art face with iOS-style corners.
pub fn avatar(parent: &NSView, x: CGFloat, y: CGFloat, size: CGFloat, face: &[u8]) -> Retained<NSView> {
    let v = NSView::initWithFrame(NSView::alloc(mtm()), rect(x, y, size, size));
    v.setWantsLayer(true);
    if let (Some(l), Some(i)) = (v.layer(), image(face, 8, 8)) {
        l.setMagnificationFilter(unsafe { kCAFilterNearest });
        l.setCornerRadius(size * 0.28);
        l.setCornerCurve(unsafe { kCACornerCurveContinuous });
        l.setMasksToBounds(true);
        show(&l, &i);
    }
    parent.addSubview(&v);
    v
}
/// The grouped-list card iOS Settings is made of.
pub fn card(parent: &NSView, frame: CGRect) -> Retained<Flipped> {
    let v = flipped(frame);
    fill(&v, &rgba(0.46, 0.46, 0.50, 0.24), 10.);
    parent.addSubview(&v);
    v
}
pub fn fill(v: &NSView, color: &NSColor, radius: CGFloat) {
    v.setWantsLayer(true);
    if let Some(l) = v.layer() {
        l.setBackgroundColor(Some(&color.CGColor()));
        l.setCornerRadius(radius);
        l.setCornerCurve(unsafe { kCACornerCurveContinuous });
    }
}
pub fn hairline(parent: &NSView, x: CGFloat, y: CGFloat, w: CGFloat) {
    let v = flipped(rect(x, y, w, 0.5));
    fill(&v, &rgba(1., 1., 1., 0.14), 0.);
    parent.addSubview(&v);
}
/// A small filled button for use inside panels.
pub fn chip(parent: &NSView, frame: CGRect, title: &str, primary: bool, action: impl Fn() + 'static) -> Retained<Press> {
    let v = flipped(frame);
    let (bg, fg) = if primary { (amber(), ink()) } else { (rgba(1., 1., 1., 0.14), rgba(1., 1., 1., 1.)) };
    fill(&v, &bg, 9.);
    let l = label(&v, rect(8., (frame.size.height - 17.) / 2., frame.size.width - 16., 17.), title, &font(13., semibold()), &fg);
    l.setAlignment(NSTextAlignment::Center);
    parent.addSubview(&v);
    press(&v, title, action)
}
