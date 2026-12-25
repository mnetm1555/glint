//! The thank-you for people who donate. Everything here changes how Glint looks and nothing in Minecraft.
use super::{Context, Result, config::Config, paths};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

pub const ABOUT: &str = "Glint is free for everyone. Supporters get a gold heart, a badge, more backgrounds, Play button colors, sparkles, snow and their own skin in Glint. Minecraft itself doesn't change.";
pub const PLAYER: &str = "Your own skin, sparkles and snow in Glint are a thank-you for supporters.";
/// The link in Customize Player and the page it opens.
pub const SKIN_HELP: (&str, &str) = ("How do I get a skin file?", "https://github.com/mnetm1555/glint/blob/main/docs/guide.md#getting-a-skin-as-a-file");
/// Under "Skin in Minecraft", for each kind of account.
pub fn skin_note(k: Option<super::config::Kind>) -> &'static str {
    use super::config::Kind::*;
    match k {
        Some(Microsoft) => "The one other players see. Free for everyone.",
        Some(Ely) => "Ely.by skins are changed on the Ely.by website.",
        _ => "Changing it takes a Microsoft account that owns Minecraft.",
    }
}
pub const WHERE: &str = "Your code is in the thank-you message and in the receipt email.";
pub const WRONG: &str = "That code isn't right. Check it against your receipt email.";

/// The first eight bytes of each code's fingerprint. The codes themselves aren't in here.
static CODES: &[u8] = include_bytes!("../../assets/codes.bin");
/// The code as Glint saves it, or None when it's wrong. Case, spaces and dashes don't matter.
pub fn check(typed: &str) -> Option<String> {
    let code: String = typed.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect();
    let print = Sha256::digest(format!("glint supporter {code}"));
    CODES.chunks_exact(8).any(|c| c == &print[..8]).then_some(code)
}

pub struct Scene { pub name: &'static str, pub picture: &'static [u8], pub small: &'static [u8] }
macro_rules! scene { ($name:literal, $big:literal, $small:literal) => {
    Scene { name: $name, picture: include_bytes!(concat!("../../assets/", $big)), small: include_bytes!(concat!("../../assets/small/", $small)) }
} }
pub static SCENES: [Scene; 5] = [
    scene!("Valley", "valley.jpg", "valley.jpg"), scene!("Night", "night.jpg", "night.jpg"), scene!("Snow", "snow.jpg", "snow.jpg"),
    scene!("Sunset", "sunset.jpg", "sunset.jpg"), scene!("Autumn", "autumn.jpg", "autumn.jpg"),
];
/// The choice after the last scene, which follows the time of year.
pub const SEASONAL: usize = SCENES.len();
pub const CHOICES: usize = SCENES.len() + 1;
pub fn choice_name(n: usize) -> &'static str { SCENES.get(n).map_or("Seasonal", |s| s.name) }
/// Which picture a choice shows today.
pub fn scene(choice: usize) -> usize { if choice == SEASONAL { season(month()) } else { choice.min(SCENES.len() - 1) } }
/// Snow from December, the valley from March, sunset from June, autumn from September.
fn season(month: u64) -> usize { match month { 12 | 1 | 2 => 2, 3..=5 => 0, 6..=8 => 3, _ => 4 } }
fn month() -> u64 { month_of(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400)) }
/// The month, 1 to 12, of a day counted from 1 January 1970.
fn month_of(day: u64) -> u64 {
    // Counting years from 1 March puts the leap day at the end.
    let d = (day + 719_468) % 146_097;
    let year = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let m = (5 * (d - (365 * year + year / 4 - year / 100)) + 2) / 153;
    if m < 10 { m + 3 } else { m - 9 }
}

/// Colors for the Play button, light enough for its dark letters.
pub const PAINTS: [(&str, [u8; 3]); 6] = [
    ("Amber", [255, 179, 77]), ("Emerald", [92, 210, 122]), ("Diamond", [104, 218, 226]), ("Rose", [255, 148, 168]), ("Amethyst", [196, 168, 255]), ("Quartz", [240, 236, 228]),
];

/// What a supporter has chosen. Numbers, so a choice this version doesn't know can't spoil the settings file.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct Looks { pub scene: usize, pub paint: usize, pub sparkles: bool, pub snow: bool, pub own_skin: bool }

impl Config {
    pub fn is_supporter(&self) -> bool { check(&self.supporter).is_some() }
    /// The chosen looks, or the usual ones without a valid code.
    pub fn looks(&self) -> Looks {
        if !self.is_supporter() { return Looks::default(); }
        Looks { scene: self.looks.scene.min(SEASONAL), paint: self.looks.paint.min(PAINTS.len() - 1), ..self.looks }
    }
}

pub fn own_skin() -> PathBuf { paths::home().join("skins/own.png") }
/// Keeps a copy, so the skin stays when the original file moves.
pub fn set_own_skin(from: &Path) -> Result<()> { paths::write(&own_skin(), &skin_file(from)?.0) }
/// A skin's bytes and whether its arms are slim, or what is wrong with the file.
pub fn skin_file(from: &Path) -> Result<(Vec<u8>, bool)> {
    const NOT: &str = "That isn't a Minecraft skin. Choose a PNG that is 64 by 64 or 64 by 32 pixels.";
    if std::fs::metadata(from).context("Couldn't open that file")?.len() > 200_000 { return Err(NOT.into()); }
    let skin = crate::skin::Skin::load(from).ok_or(NOT)?;
    Ok((std::fs::read(from).context("Couldn't open that file")?, skin.slim()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn months() {
        // 1 January 1970, 29 February 2024, 1 March 2024, 25 December 2026, 31 December 2100.
        assert_eq!([0, 19_782, 19_783, 20_812, 47_846].map(month_of), [1, 2, 3, 12, 12]);
        assert_eq!((1..=12).map(season).collect::<Vec<_>>(), [2, 2, 0, 0, 0, 3, 3, 3, 4, 4, 4, 2]);
    }
    #[test]
    fn looks_need_a_code() {
        assert!(check("").is_none() && check("GLINT-AAAA-AAAA-AAAA").is_none());
        let mut c = Config::default();
        c.looks = Looks { scene: 1, paint: 2, sparkles: true, snow: true, own_skin: true };
        assert_eq!(c.looks(), Looks::default());
        c.supporter = "nonsense".into();
        assert_eq!(c.looks(), Looks::default());
        // Codes given out by hand may be missing from the list. The real codes are only on the machine that makes releases.
        let Ok(codes) = std::fs::read_to_string("dist/supporter/codes.txt") else { return };
        assert!(codes.lines().all(|c| check(c).is_some()) && codes.lines().count() * 8 <= CODES.len());
        let code = codes.lines().last().unwrap();
        c.supporter = check(&format!("  {} ", code.to_lowercase().replace('-', " "))).unwrap();
        assert_eq!(c.looks(), c.looks);
        c.looks = Looks { scene: 99, paint: 99, ..c.looks };
        assert_eq!((scene(c.looks().scene) < SCENES.len(), c.looks().paint), (true, PAINTS.len() - 1));
    }
    #[test]
    fn odd_files_are_not_skins() {
        assert!(skin_file("Cargo.toml".as_ref()).is_err() && skin_file("assets/glint.png".as_ref()).is_err() && skin_file("nowhere.png".as_ref()).is_err());
    }
}
