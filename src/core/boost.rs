//! Boost FPS: a set of speed mods from Modrinth that one switch adds and turns off again.
use super::{Result, config::Instance, mods::{self, Hit, Local, Manual}, paths};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

/// Modrinth id and name.
const MODS: [(&str, &str); 5] = [
    ("AANobbMI", "Sodium"), ("gvQqBUqZ", "Lithium"), ("uXXizFIs", "FerriteCore"), ("NNAgCjsB", "Entity Culling"), ("5ZwdcRci", "ImmediatelyFast"),
];
/// Under the Fast Mod box for new instances.
pub const NOTE: &str = "Adds Sodium, Lithium and 3 more from Modrinth";
/// What Glint shows before it adds anything.
pub fn question(i: &Instance) -> String {
    let names = MODS.map(|m| m.1);
    let api = if i.loader == super::config::Loader::Fabric { " Fabric API comes along if it's missing." } else { "" };
    format!("Glint gets {} and {} from Modrinth for {}.{api}", names[..4].join(", "), names[4], i.name)
}

/// The files the switch added itself, by Modrinth id. Mods that were there before are never touched.
#[derive(Default, Serialize, Deserialize)]
struct Saved { on: bool, files: BTreeMap<String, String> }
fn path(i: &Instance) -> PathBuf { paths::meta().join("mods").join(format!("{}.boost.json", i.id)) }
fn load(i: &Instance) -> Saved { std::fs::read(path(i)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn save(i: &Instance, s: &Saved) -> Result<()> { paths::write(&path(i), &serde_json::to_vec_pretty(s).unwrap()) }
pub fn forget(i: &Instance) { let _ = std::fs::remove_file(path(i)); }
pub fn is_on(i: &Instance) -> bool { load(i).on }

fn plain(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase() }
fn file_name(m: &Local) -> String { m.file.file_name().unwrap_or_default().to_string_lossy().trim_end_matches(".disabled").to_string() }
fn set(i: &Instance, file: &str, on: bool) -> Result<bool> {
    match mods::local(i).iter().find(|m| file_name(m) == file) {
        Some(m) => mods::set_enabled(m, on).map(|_| true),
        None => Ok(false),
    }
}

/// Adds the mods, or turns them back on. Gives a title and a message about what happened.
pub fn turn_on(i: &Instance) -> (String, String) {
    let mut saved = load(i);
    let (mut added, mut there, mut problems) = (vec![], vec![], Vec::<Manual>::new());
    for (id, title) in MODS {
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
    use crate::core::config::Loader;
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
    fn titles_match_without_spaces_or_case() { assert_eq!(plain("Entity Culling"), plain("EntityCulling")); }
}
