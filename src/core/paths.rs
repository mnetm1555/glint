use super::{Context, Result};
use std::{path::{Component, Path, PathBuf}, sync::RwLock};

/// Settings, sign-ins and skins live here. `GLINT_HOME` overrides it for tests.
pub fn home() -> PathBuf {
    if let Some(p) = std::env::var_os("GLINT_HOME") {
        return p.into();
    }
    if let (true, Some(p)) = (cfg!(windows), std::env::var_os("APPDATA")) { return PathBuf::from(p).join("Glint"); }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    if cfg!(target_os = "macos") { return home.join("Library/Application Support/Glint"); }
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local/share")).join("glint")
}
/// The folder chosen for the game files, once it has been looked up.
static CHOSEN: RwLock<Option<Option<PathBuf>>> = RwLock::new(None);
fn note() -> PathBuf { home().join("folder.txt") }
pub fn chosen() -> Option<PathBuf> {
    if let Some(c) = &*CHOSEN.read().unwrap() { return c.clone(); }
    let c = std::fs::read_to_string(note()).ok().map(|s| PathBuf::from(s.trim_end_matches(['\r', '\n']))).filter(|p| p.is_absolute());
    CHOSEN.write().unwrap().insert(c).clone()
}
pub fn choose(to: Option<&Path>) -> Result<()> {
    match to {
        Some(p) => write(&note(), p.to_str().ok_or("Glint can't use a folder with that name.")?.as_bytes())?,
        None => if note().exists() { std::fs::remove_file(note()).context("Couldn't save the choice")? },
    }
    *CHOSEN.write().unwrap() = Some(to.map(Into::into));
    Ok(())
}
/// What to say when the chosen folder has gone, for example with a drive that was unplugged.
pub fn missing() -> Option<String> {
    chosen().filter(|p| !p.is_dir()).map(|p| format!("The game files folder isn't there: {}. Connect its drive, or pick a folder under Game files in Settings.", p.display()))
}
/// Minecraft, worlds, mods and Java live here: the chosen folder, or the same one as everything else.
pub fn root() -> PathBuf { chosen().unwrap_or_else(home) }
pub fn meta() -> PathBuf { root().join("meta") }
pub fn libraries() -> PathBuf { root().join("libraries") }
pub fn assets() -> PathBuf { root().join("assets") }
pub fn game() -> PathBuf { root().join("game") }
pub fn instances() -> PathBuf { root().join("instances") }
pub fn game_log() -> PathBuf { root().join("logs/game.log") }

/// Joins a path from downloaded metadata, refusing anything that would leave `base`.
pub fn join(base: &Path, rel: &str) -> Result<PathBuf> {
    let p = Path::new(rel);
    if rel.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) || cfg!(windows) && rel.contains(':') {
        return Err(format!("Unsafe path in download list: {rel}"));
    }
    // Going through the components gives Windows its own separators.
    Ok(base.join(p.components().collect::<PathBuf>()))
}

pub fn write(path: &Path, data: &[u8]) -> Result<()> {
    // Otherwise an unplugged drive's folder would be made again, empty, on the main one.
    if let Some(m) = missing() && path.starts_with(root()) { return Err(m); }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).context(format!("Couldn't create {}", d.display()))?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data)
        .and_then(|_| std::fs::rename(&tmp, path))
        .context(format!("Couldn't write {}", path.display()))
}
