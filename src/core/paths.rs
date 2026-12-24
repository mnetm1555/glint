use super::{Context, Result};
use std::path::{Component, Path, PathBuf};

/// Everything the launcher writes lives here. `GLINT_HOME` overrides it for tests.
pub fn root() -> PathBuf {
    if let Some(p) = std::env::var_os("GLINT_HOME") {
        return p.into();
    }
    if let (true, Some(p)) = (cfg!(windows), std::env::var_os("APPDATA")) { return PathBuf::from(p).join("Glint"); }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    if cfg!(target_os = "macos") { return home.join("Library/Application Support/Glint"); }
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local/share")).join("glint")
}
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
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).context(format!("Couldn't create {}", d.display()))?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data)
        .and_then(|_| std::fs::rename(&tmp, path))
        .context(format!("Couldn't write {}", path.display()))
}
