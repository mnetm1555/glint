//! Boost FPS: a set of speed mods from Modrinth that one switch adds and turns off again.
use super::{Result, config::{Instance, Loader}, mods::{self, Hit, Local, Manual}, paths};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, path::PathBuf};

/// Modrinth id, name and what it does.
pub const MODS: [(&str, &str, &str); 5] = [
    ("AANobbMI", "Sodium", "Draws the world faster"),
    ("gvQqBUqZ", "Lithium", "Makes mobs and physics lighter"),
    ("uXXizFIs", "FerriteCore", "Uses less memory"),
    ("NNAgCjsB", "Entity Culling", "Skips mobs and chests you can't see"),
    ("5ZwdcRci", "ImmediatelyFast", "Speeds up text, menus and items"),
];
/// Which of `MODS` are ticked.
pub type Picks = [bool; MODS.len()];
pub const ALL: Picks = [true; MODS.len()];
pub fn any(p: Picks) -> bool { p.contains(&true) }
/// Under the Fast Mod box for new instances.
pub fn note(p: Picks) -> String {
    let names: Vec<&str> = MODS.iter().zip(p).filter(|(_, on)| *on).map(|(m, _)| m.1).collect();
    match names[..] {
        [] => "No mods ticked".into(),
        [a] => a.into(),
        [a, b] => format!("{a} and {b}"),
        [a, b, ..] => format!("{a}, {b} and {} more", names.len() - 2),
    }
}
/// What Glint says above the list of mods.
pub fn question(name: Option<&str>, loader: Loader) -> String {
    let api = if loader == Loader::Fabric { " Fabric API comes along if one of them needs it." } else { "" };
    match name {
        Some(n) => format!("Glint gets the ticked mods from Modrinth for {n}.{api}"),
        None => format!("Glint gets the ticked mods from Modrinth after you press Create.{api}"),
    }
}

/// The files the switch added itself, by Modrinth id. Mods that were there before are never touched.
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    on: bool,
    files: BTreeMap<String, String>,
    /// Mods that were unticked, by Modrinth id. Version 0.1.5 had no choice, so its files don't have this.
    #[serde(default)]
    skip: BTreeSet<String>,
}
fn path(i: &Instance) -> PathBuf { paths::meta().join("mods").join(format!("{}.boost.json", i.id)) }
fn load(i: &Instance) -> Saved { std::fs::read(path(i)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn save(i: &Instance, s: &Saved) -> Result<()> { paths::write(&path(i), &serde_json::to_vec_pretty(s).unwrap()) }
pub fn forget(i: &Instance) { let _ = std::fs::remove_file(path(i)); }
pub fn is_on(i: &Instance) -> bool { load(i).on }
/// The ticks from last time, or all of them.
pub fn picks(i: &Instance) -> Picks { let s = load(i); MODS.map(|m| !s.skip.contains(m.0)) }

fn plain(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase() }
fn file_name(m: &Local) -> String { m.file.file_name().unwrap_or_default().to_string_lossy().trim_end_matches(".disabled").to_string() }
fn set(i: &Instance, file: &str, on: bool) -> Result<bool> {
    match mods::local(i).iter().find(|m| file_name(m) == file) {
        Some(m) => mods::set_enabled(m, on).map(|_| true),
        None => Ok(false),
    }
}

/// Adds the ticked mods, or turns them back on. Gives a title and a message about what happened.
pub fn turn_on(i: &Instance, picks: Picks) -> (String, String) {
    let mut saved = load(i);
    let (mut added, mut there, mut problems) = (vec![], vec![], Vec::<Manual>::new());
    saved.skip = MODS.iter().zip(picks).filter(|(_, on)| !on).map(|(m, _)| m.0.to_string()).collect();
    for ((id, title, _), wanted) in MODS.into_iter().zip(picks) {
        if !wanted {
            // Only a file Glint added itself. A copy of your own stays as it is.
            if let Some(f) = saved.files.get(id) { let _ = set(i, f, false); }
            continue;
        }
        if let Some(f) = saved.files.get(id) && set(i, f, true) == Ok(true) { added.push(title); continue; }
        // Someone can have the mod from a pack or a file of their own, without a record from Modrinth.
        if mods::installed_keys(i).contains(id) || mods::local(i).iter().any(|m| plain(&m.title) == plain(title)) { there.push(title); continue; }
        let hit = Hit {
            id: id.into(), title: title.into(), summary: String::new(), author: String::new(), downloads: 0, icon: None,
            page: format!("https://modrinth.com/mod/{id}"),
        };
        problems.extend(mods::install(&hit, i));
        if let Some(f) = mods::installed_file(i, id) { saved.files.insert(id.into(), f); added.push(title); }
    }
    saved.on = !added.is_empty() || !there.is_empty();
    let links: Vec<Manual> = problems.iter().filter(|m| !m.file.is_empty()).cloned().collect();
    let kept = save(i, &saved).and_then(|_| mods::add_missing(i, &links));
    let (title, mut message) = report(&added, &there, &problems, i);
    if let Err(e) = kept { message = format!("{message} {e}"); }
    (title, message)
}
fn report(added: &[&str], there: &[&str], problems: &[Manual], i: &Instance) -> (String, String) {
    let title = if added.is_empty() && there.is_empty() { "No speed mods added" } else { "Speed mods are on" };
    let mut parts = vec![];
    if !added.is_empty() { parts.push(format!("Added to {}: {}.", i.name, added.join(", "))); }
    if !there.is_empty() { parts.push(format!("Already there: {}.", there.join(", "))); }
    let (none, failed): (Vec<_>, Vec<_>) = problems.iter().partition(|m| m.reason.starts_with("No "));
    let names = |l: &[&Manual]| l.iter().map(|m| m.title.as_str()).collect::<Vec<_>>().join(", ");
    if !none.is_empty() { parts.push(format!("Not made for this version: {}.", names(&none))); }
    if let Some(f) = failed.first() {
        parts.push(format!("Didn't work: {}. {}.", names(&failed), f.reason.trim_end_matches('.')));
        if failed.iter().any(|m| !m.file.is_empty()) { parts.push("The links are in Mods, under Installed.".into()); }
    }
    (title.into(), parts.join(" "))
}

/// Turns off what the switch added. Fabric API stays, because other mods may need it.
pub fn turn_off(i: &Instance) -> Result<()> {
    let mut saved = load(i);
    for f in saved.files.values() { set(i, f, false)?; }
    saved.on = false;
    save(i, &saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn manual(title: &str, reason: &str, file: &str) -> Manual { Manual { title: title.into(), page: String::new(), reason: reason.into(), file: file.into() } }
    #[test]
    fn says_what_happened() {
        let i = Instance::new("My Pack", "1.21.1", Loader::Fabric);
        let (t, m) = report(&["Lithium"], &["Sodium"], &[manual("FerriteCore", "No Fabric file for Minecraft 1.21.1", ""), manual("ImmediatelyFast", "The download failed", "a.jar")], &i);
        assert_eq!(t, "Speed mods are on");
        assert_eq!(m, "Added to My Pack: Lithium. Already there: Sodium. Not made for this version: FerriteCore. Didn't work: ImmediatelyFast. The download failed. The links are in Mods, under Installed.");
        assert_eq!(report(&[], &[], &[manual("Sodium", "Couldn't reach Modrinth", "")], &i).0, "No speed mods added");
    }
    #[test]
    fn names_what_is_ticked() {
        assert_eq!(note(ALL), "Sodium, Lithium and 3 more");
        assert_eq!(note([false, false, true, true, true]), "FerriteCore, Entity Culling and 1 more");
        assert_eq!(note([false, true, false, true, false]), "Lithium and Entity Culling");
        assert_eq!(note([true, false, false, false, false]), "Sodium");
        assert!(!any([false; 5]) && any([false, false, false, false, true]));
    }
    #[test]
    fn files_from_0_1_5_have_everything_ticked() {
        let s: Saved = serde_json::from_str(r#"{"on":true,"files":{"AANobbMI":"sodium.jar"}}"#).unwrap();
        assert!(s.on && s.skip.is_empty() && s.files.len() == 1);
    }
    #[test]
    fn titles_match_without_spaces_or_case() { assert_eq!(plain("Entity Culling"), plain("EntityCulling")); }
}
