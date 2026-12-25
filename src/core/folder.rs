//! Choosing where the big files live: Minecraft, worlds, mods and Java. Settings, sign-ins and skins stay at home.
use super::{Context, Result, net::Progress, paths};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, io::ErrorKind, path::{Path, PathBuf}, sync::atomic::Ordering::Relaxed};

/// The folders that belong to the game files. Nothing else is ever moved or deleted.
const ITEMS: [&str; 10] = ["assets", "cache", "game", "instances", "java", "libraries", "logs", "meta", "natives", "versions"];
/// In the new folder while files are being copied, so a copy that was cut short isn't taken for a whole one.
const MARK: &str = ".glint-moving";

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub to: PathBuf,
    /// Glint's files are already there, so there is nothing to move.
    pub found: bool,
    pub bytes: u64,
}
impl Plan {
    pub fn question(&self) -> (&'static str, String) {
        if self.found && !has_files(&self.to) { return ("Use this folder?", format!("Glint would start with no game files in {}. Your worlds stay in the folder that's missing now.", self.to.display())); }
        if self.found { return ("Use the files in this folder?", format!("{} already has Glint's files in it. The ones you use now stay where they are.", self.to.display())); }
        ("Move your files?", format!("{} of game files, with your worlds and mods, would move to {}.", size_text(self.bytes), self.to.display()))
    }
}
pub fn size_text(bytes: u64) -> String {
    if bytes < 1_000_000_000 { format!("{} MB", bytes.div_ceil(1_000_000)) } else { format!("{:.1} GB", bytes as f64 / 1e9) }
}
/// Under the "Game files" title.
pub fn about() -> String {
    if let Some(m) = paths::missing() { return m; }
    format!("Minecraft, worlds, mods and Java are in {}.", paths::root().display()) }

fn has_files(d: &Path) -> bool { d.join("meta/manifest.json").exists() && !d.join(MARK).exists() }
fn is_empty(d: &Path) -> bool {
    fs::read_dir(d).is_ok_and(|mut l| l.all(|e| e.is_ok_and(|e| [".DS_Store", "desktop.ini"].contains(&&*e.file_name().to_string_lossy()))))
}
fn items(d: &Path) -> impl Iterator<Item = &'static str> { ITEMS.into_iter().filter(move |i| d.join(i).symlink_metadata().is_ok()) }

/// Looks at a folder someone picked; None is the usual one. Changes nothing.
pub fn plan(picked: Option<&Path>) -> Result<Plan> {
    if let Some(m) = paths::missing() && picked.is_none_or(|p| !has_files(p)) {
        // Nothing can be moved from a drive that isn't there, but another folder can still be used.
        let to = picked.map_or_else(paths::home, |p| if is_empty(p) { p.into() } else { p.join("Glint") });
        return if items(&to).next().is_none() || has_files(&to) { Ok(Plan { found: true, to, bytes: 0 }) } else { Err(m) };
    }
    let from = paths::root();
    let real = |p: &Path| p.canonicalize().unwrap_or(p.into());
    let to = match picked {
        None => paths::home(),
        Some(p) => {
            if p.to_str().is_none() { return Err("Glint can't use a folder with that name.".into()); }
            let test = p.join(".glint-test");
            fs::write(&test, b"").map_err(|e| format!("Glint can't save files in {}: {e}", p.display()))?;
            let _ = fs::remove_file(test);
            // Never spreads its folders out between someone's own files.
            if has_files(p) || p.join(MARK).exists() || is_empty(p) { p.into() } else { p.join("Glint") }
        }
    };
    let (a, b) = (real(&from), to.parent().map_or(to.clone(), |d| real(d).join(to.file_name().unwrap_or_default())));
    let b = if to.exists() { real(&to) } else { b };
    if a == b { return Err("Glint's files are already in that folder.".into()); }
    if a.starts_with(&b) || b.starts_with(&a) { return Err("Pick a folder outside the one Glint uses now.".into()); }
    let found = has_files(&to);
    if !found && !to.join(MARK).exists() && items(&to).any(|i| !is_empty(&to.join(i))) { return Err(format!("There are already other files in {}. Pick an empty folder.", to.display())); }
    let mut bytes = 0;
    if !found { for i in items(&from) { walk(&from.join(i), &mut |_, m| { bytes += m.len(); Ok(()) })?; } }
    Ok(Plan { to, found, bytes })
}
/// Every file below `p`. Links are given as they are and never followed.
fn walk(p: &Path, f: &mut dyn FnMut(&Path, &fs::Metadata) -> Result<()>) -> Result<()> {
    let m = p.symlink_metadata().context(format!("Couldn't read {}", p.display()))?;
    if !m.is_dir() { return f(p, &m); }
    for e in fs::read_dir(p).context(format!("Couldn't read {}", p.display()))? {
        walk(&e.context("Couldn't read a folder")?.path(), f)?;
    }
    Ok(())
}

fn settle(to: &Path) -> Result<()> { paths::choose((to != paths::home()).then_some(to)) }
/// Uses the new folder and leaves the old files alone.
pub fn switch(to: &Path) -> Result<()> {
    fs::create_dir_all(to).context(format!("Couldn't create {}", to.display()))?;
    settle(to)
}

#[derive(Serialize, Deserialize)]
struct Journal { from: PathBuf, to: PathBuf }
fn journal() -> PathBuf { paths::home().join("moving.json") }
/// Puts everything back if Glint was stopped in the middle of a move within one drive.
pub fn recover() {
    let Some(j) = fs::read(journal()).ok().and_then(|b| serde_json::from_slice::<Journal>(&b).ok()) else { return };
    if paths::root() != j.to { back(&j.from, &j.to); }
    let _ = fs::remove_file(journal());
}
fn back(from: &Path, to: &Path) {
    for i in items(to) { if !from.join(i).exists() { let _ = fs::rename(to.join(i), from.join(i)); } }
    rewrite(from, to, from);
}

/// Moves the game files. The old ones are only deleted after every new one is in place.
/// Gives a warning if some of them couldn't be deleted.
pub fn relocate(to: &Path, p: &Progress) -> Result<Option<String>> {
    if let Some(m) = paths::missing() { return Err(m); }
    let from = paths::root();
    fs::create_dir_all(to).context(format!("Couldn't create {}", to.display()))?;
    let mark = to.join(MARK);
    if mark.exists() { clear(to); let _ = fs::remove_file(&mark); }
    for i in items(to) { let _ = fs::remove_dir(to.join(i)); }
    paths::write(&journal(), &serde_json::to_vec(&Journal { from: from.clone(), to: to.into() }).unwrap())?;
    let mut other_drive = false;
    for (n, i) in items(&from).enumerate() {
        match fs::rename(from.join(i), to.join(i)) {
            Ok(()) => {}
            Err(e) if n == 0 && e.kind() == ErrorKind::CrossesDevices => { other_drive = true; break; }
            Err(e) => {
                back(&from, to);
                let _ = fs::remove_file(journal());
                return Err(format!("Couldn't move \"{i}\": {e}. Everything is still in the old folder."));
            }
        }
    }
    if !other_drive {
        rewrite(to, &from, to);
        let done = settle(to);
        if done.is_err() { back(&from, to); }
        let _ = fs::remove_file(journal());
        return done.map(|_| None);
    }
    let _ = fs::remove_file(journal());
    paths::write(&mark, b"")?;
    let copied = items(&from).try_for_each(|i| copy(&from.join(i), &to.join(i), &from, to, p)).and_then(|_| { rewrite(to, &from, to); settle(to) });
    if let Err(e) = copied {
        clear(to);
        let _ = fs::remove_file(&mark);
        return Err(e);
    }
    let _ = fs::remove_file(&mark);
    Ok((!clear(&from)).then(|| format!("Some old files couldn't be deleted. You can delete what's left in {}.", from.display())))
}
/// Deletes the game files in a folder, and nothing else in it.
fn clear(d: &Path) -> bool { items(d).fold(true, |ok, i| fs::remove_dir_all(d.join(i)).is_ok() && ok) }

fn copy(a: &Path, b: &Path, from: &Path, to: &Path, p: &Progress) -> Result<()> {
    p.check()?;
    let trouble = |e: std::io::Error| match e.kind() {
        ErrorKind::StorageFull => "There isn't enough space in the new folder. Everything is still in the old one.".to_string(),
        _ => format!("Couldn't copy {}: {e}. Everything is still in the old folder.", a.display()),
    };
    let m = a.symlink_metadata().map_err(trouble)?;
    if m.file_type().is_symlink() {
        // The one Glint makes for very old versions is made again on the next start.
        if a.file_name().is_some_and(|n| n == "resources") { return Ok(()); }
        return copy_link(a, b, from, to);
    }
    if m.is_dir() {
        fs::create_dir_all(b).map_err(trouble)?;
        for e in fs::read_dir(a).map_err(trouble)? {
            let e = e.map_err(trouble)?;
            copy(&e.path(), &b.join(e.file_name()), from, to, p)?;
        }
        return Ok(());
    }
    if fs::copy(a, b).map_err(trouble)? != m.len() || fs::metadata(b).map_err(trouble)?.len() != m.len() {
        return Err(format!("{} changed while it was being copied. Everything is still in the old folder.", a.display()));
    }
    // Java compares these times to know whether its own files are untouched.
    if let (Ok(t), Ok(f)) = (m.modified(), fs::File::options().write(true).open(b)) { let _ = f.set_modified(t); }
    p.done.fetch_add(m.len(), Relaxed);
    Ok(())
}
#[cfg(unix)]
fn copy_link(a: &Path, b: &Path, from: &Path, to: &Path) -> Result<()> {
    let target = fs::read_link(a).context(format!("Couldn't read {}", a.display()))?;
    let target = target.strip_prefix(from).map_or(target.clone(), |inside| to.join(inside));
    super::system::link(target, b).context(format!("Couldn't copy {}", a.display()))
}
#[cfg(windows)]
fn copy_link(a: &Path, _: &Path, _: &Path, _: &Path) -> Result<()> {
    Err(format!("{} is a link to another folder, and Glint can't move those. Everything is still in the old folder.", a.display()))
}

/// Swaps one folder for another inside a text, but not where it's only the start of a longer name, as in Glint and Glint2.
fn repoint(s: &str, old: &str, new: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(i) = rest.find(old) {
        let after = &rest[i + old.len()..];
        out.push_str(&rest[..i]);
        out.push_str(if after.is_empty() || after.starts_with(['/', '\\', ':', ';', '"']) { new } else { old });
        rest = after;
    }
    out + rest
}
/// Saved install notes name files by their full path. This points them at the new folder.
fn rewrite(dir: &Path, old: &Path, new: &Path) {
    let (old, new) = (old.to_string_lossy(), new.to_string_lossy());
    fn walk(v: &mut Value, old: &str, new: &str) {
        match v {
            Value::String(s) => *s = repoint(s, old, new),
            Value::Array(l) => l.iter_mut().for_each(|v| walk(v, old, new)),
            Value::Object(o) => o.values_mut().for_each(|v| walk(v, old, new)),
            _ => {}
        }
    }
    for d in ["meta/ready", "meta/neoforge"] {
        for f in fs::read_dir(dir.join(d)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")) {
            let Some(mut v) = fs::read(&f).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { continue };
            walk(&mut v, &old, &new);
            let _ = fs::write(&f, serde_json::to_vec(&v).unwrap());
        }
    }
    let games = fs::read_dir(dir.join("instances")).into_iter().flatten().flatten().map(|e| e.path()).chain([dir.join("game")]);
    for link in games.map(|g| g.join("resources")).filter(|l| l.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink())) {
        let _ = if cfg!(windows) { fs::remove_dir(&link) } else { fs::remove_file(&link) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn put(p: PathBuf, s: &str) { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, s).unwrap(); }
    #[test]
    fn only_whole_folder_names_are_swapped() {
        assert_eq!(repoint("-Dx=/a/Glint/y:/a/Glint2/z:/a/Glint", "/a/Glint", "/b"), "-Dx=/b/y:/a/Glint2/z:/b");
        assert_eq!(repoint(r"C:\G\x;C:\Gx", r"C:\G", r"D:\G"), r"D:\G\x;C:\Gx");
    }
    /// Moves whatever GLINT_HOME uses now to GLINT_OTHER, or back home without it.
    #[test]
    #[ignore]
    fn move_for_real() {
        assert!(std::env::var("GLINT_HOME").is_ok());
        let other = std::env::var("GLINT_OTHER").ok().map(PathBuf::from);
        let p = plan(other.as_deref()).unwrap();
        println!("{}", p.question().1);
        let t = std::time::Instant::now();
        let done = relocate(&p.to, &Progress::default());
        println!("{done:?} after {:.1}s, now in {}", t.elapsed().as_secs_f32(), paths::root().display());
        done.unwrap();
    }
    /// One test, because the chosen folder is shared by the whole program.
    #[test]
    #[ignore]
    fn moving_there_and_back() {
        let base = PathBuf::from(std::env::var("GLINT_HOME").expect("set GLINT_HOME to an empty folder"));
        assert!(!base.exists() || is_empty(&base), "GLINT_HOME must be empty");
        let old = base.to_string_lossy().into_owned();
        put(base.join("config.json"), "{}");
        put(base.join("meta/manifest.json"), "{}");
        put(base.join("instances/a/saves/World/level.dat"), "world");
        put(base.join("meta/ready/x.json"), &serde_json::json!({ "java": base.join("java/bin/java"), "jvm_args": [format!("-Dx={old}/assets/y.xml")], "n": 3 }).to_string());
        let other = std::env::var("GLINT_OTHER").map_or(base.with_extension("other"), PathBuf::from);
        put(other.join("holiday.jpg"), "mine");
        let look = |d: &Path| {
            assert_eq!(fs::read_to_string(d.join("instances/a/saves/World/level.dat")).unwrap(), "world");
            let v: Value = serde_json::from_slice(&fs::read(d.join("meta/ready/x.json")).unwrap()).unwrap();
            assert_eq!(v["java"], d.join("java/bin/java").to_str().unwrap());
            assert_eq!(v["jvm_args"][0], format!("-Dx={}/assets/y.xml", d.display()));
        };
        // Refuses folders inside its own.
        fs::create_dir_all(base.join("inner")).unwrap();
        assert!(plan(Some(&base.join("inner"))).is_err() && plan(None).is_err());
        let p = plan(Some(&other)).unwrap();
        assert_eq!((p.to.clone(), p.found), (other.join("Glint"), false));
        assert!(p.bytes > 5);
        // Cancelling a copy leaves the old files, and nothing in the new folder.
        let stop = Progress::default(); stop.cancel.store(true, Relaxed);
        if std::env::var("GLINT_OTHER").is_ok() { assert!(relocate(&p.to, &stop).is_err()); assert!(items(&p.to).next().is_none()); look(&base); }
        assert_eq!(relocate(&p.to, &Progress::default()), Ok(None));
        assert_eq!(paths::root(), p.to);
        look(&p.to);
        assert!(items(&base).next().is_none() && base.join("config.json").exists() && other.join("holiday.jpg").exists());
        assert!(!p.to.join(MARK).exists() && !journal().exists());
        // A move that was cut short goes back on the next start.
        let one_drive = std::env::var("GLINT_OTHER").is_err();
        if one_drive { fs::rename(p.to.join("instances"), base.join("instances")).unwrap(); }
        fs::write(journal(), serde_json::to_vec(&Journal { from: p.to.clone(), to: base.clone() }).unwrap()).unwrap();
        recover();
        look(&p.to);
        // The drive goes away.
        fs::rename(&other, base.with_extension("gone")).ok().map(|_| {
            assert!(paths::missing().is_some() && relocate(&base, &Progress::default()).is_err());
            assert!(paths::write(&p.to.join("meta/a"), b"").is_err() && !p.to.exists());
            fs::rename(base.with_extension("gone"), &other).unwrap();
        });
        let home = plan(None).unwrap();
        assert_eq!((home.to.clone(), home.found), (base.clone(), false));
        assert_eq!(relocate(&home.to, &Progress::default()), Ok(None));
        assert_eq!((paths::root(), paths::chosen()), (base.clone(), None));
        look(&base);
        fs::remove_dir_all(&base).unwrap(); fs::remove_dir_all(&other).unwrap();
    }
}
