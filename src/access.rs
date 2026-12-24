//! Less flashing and motion, and higher contrast. On when chosen in Glint or in the system's own settings.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static CALM: AtomicBool = AtomicBool::new(false);
static CONTRAST: AtomicBool = AtomicBool::new(false);
#[cfg(not(target_os = "macos"))]
static SYSTEM: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];

/// Under the switches.
pub const CALM_NOTE: &str = "Turns off the easter eggs and movement here. In Minecraft it hides lightning flashes and stops the screen from warping.";
pub const CONTRAST_NOTE: &str = "Brighter text on solid panels, instead of see-through ones.";

pub fn choose(calm: bool, contrast: bool) {
    CALM.store(calm, Relaxed);
    CONTRAST.store(contrast, Relaxed);
}
/// Whether easter eggs and animations stay off.
pub fn calm() -> bool { CALM.load(Relaxed) || system_calm() }
pub fn contrast() -> bool { CONTRAST.load(Relaxed) || system_contrast() }
/// How visible see-through white is. Text turns solid, and lines and boxes stand out more.
pub fn white(a: f64) -> f64 {
    if !contrast() || a <= 0. { a } else if a >= 0.5 { 1. } else if a >= 0.4 { 0.75 } else { (a * 1.8).min(0.5) }
}

#[cfg(target_os = "macos")]
pub fn system_calm() -> bool { objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() }
#[cfg(target_os = "macos")]
pub fn system_contrast() -> bool { objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast() }
#[cfg(not(target_os = "macos"))]
pub fn system_calm() -> bool { SYSTEM[0].load(Relaxed) }
#[cfg(not(target_os = "macos"))]
pub fn system_contrast() -> bool { SYSTEM[1].load(Relaxed) }

/// Asks the system once, at the start.
#[cfg(windows)]
pub fn ask_system() {
    use windows_sys::Win32::UI::{Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW}, WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST, SystemParametersInfoW}};
    let mut animate = 1i32;
    let mut h: HIGHCONTRASTW = unsafe { std::mem::zeroed() };
    h.cbSize = size_of::<HIGHCONTRASTW>() as u32;
    unsafe {
        if SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animate).cast(), 0) != 0 { SYSTEM[0].store(animate == 0, Relaxed); }
        if SystemParametersInfoW(SPI_GETHIGHCONTRAST, h.cbSize, (&raw mut h).cast(), 0) != 0 { SYSTEM[1].store(h.dwFlags & HCF_HIGHCONTRASTON != 0, Relaxed); }
    }
}
/// Asks the desktop once, at the start. GNOME and the desktops built on it answer; others leave both off.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn ask_system() {
    let get = |schema: &str, key: &str| std::process::Command::new("gsettings").args(["get", schema, key]).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    SYSTEM[0].store(get("org.gnome.desktop.interface", "enable-animations") == "false", Relaxed);
    SYSTEM[1].store(get("org.gnome.desktop.a11y.interface", "high-contrast") == "true", Relaxed);
}

/// Minecraft's own settings against flashes and a warping screen, put into the text of its options file.
pub fn calm_options(text: &str) -> String {
    const WANTED: [(&str, &str); 3] = [("hideLightningFlashes", "true"), ("screenEffectScale", "0.0"), ("darknessEffectScale", "0.0")];
    let key = |l: &str| WANTED.iter().any(|w| l.split(':').next() == Some(w.0));
    let mut out: Vec<String> = text.lines().filter(|l| !key(l)).map(Into::into).collect();
    out.extend(WANTED.map(|(k, v)| format!("{k}:{v}")));
    out.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calms_minecraft_and_keeps_the_rest() {
        let t = calm_options("version:5141\nhideLightningFlashes:false\nfov:0.5\nscreenEffectScale:1.0\n");
        assert_eq!(t, "version:5141\nfov:0.5\nhideLightningFlashes:true\nscreenEffectScale:0.0\ndarknessEffectScale:0.0\n");
        assert_eq!(calm_options(&t), t);
        assert_eq!(calm_options("").lines().count(), 3);
    }
}
