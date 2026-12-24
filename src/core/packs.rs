//! Modrinth modpacks: a zip holding a list of files to download and folders to copy.
use super::{Context, Result, config::{Instance, Loader}, neoforge, mods::{self, Hit, Manual, ask, build, hits, s}, net::{self, Download, Progress}, paths};
use serde::Deserialize;
use std::{collections::HashMap, fs::File, path::Path, sync::{Mutex, atomic::Ordering::Relaxed}};
use zip::ZipArchive;

#[derive(Deserialize)]
struct Index { name: String, files: Vec<Entry>, dependencies: HashMap<String, String> }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry { path: String, hashes: HashMap<String, String>, #[serde(default)] env: HashMap<String, String>, downloads: Vec<String>, file_size: Option<u64> }

/// The hosts Modrinth's format allows packs to download from.
const HOSTS: [&str; 4] = ["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];
const UNSUPPORTED: [(&str, &str); 2] = [("forge", "Forge"), ("quilt-loader", "Quilt")];

pub fn search(text: &str) -> Result<Vec<Hit>> {
    let order = if text.is_empty() { "downloads" } else { "relevance" };
    Ok(hits(&ask("/search", &[("query", text), ("facets", r#"[["categories:fabric","categories:neoforge"],["project_type:modpack"]]"#), ("index", order), ("limit", "40")])?))
}

pub fn install(hit: &Hit, p: &Progress) -> Result<Instance> {
    let mut v = ask(&format!("/project/{}/version", hit.id), &[("loaders", "[\"fabric\",\"neoforge\"]")])?;
    keep_supported(&mut v);
    let b = build(&v, &hit.page).ok_or("This pack has no Fabric or NeoForge version")?;
    let url = b.url.ok_or("Modrinth has no download for this pack")?;
    if !b.name.ends_with(".mrpack") { return Err("This pack isn't in Modrinth's format".into()); }
    let file = paths::root().join("cache/packs").join(format!("{}.mrpack", s(&hit.id.clone().into())));
    net::fetch_all(vec![Download { url, path: file.clone(), sha1: b.sha1, size: b.size }], &Progress::default())?;
    p.check()?;
    install_file(&file, p)
}

/// Modrinth's loader filter lets some Forge builds of a pack through.
fn keep_supported(versions: &mut serde_json::Value) {
    if let Some(v) = versions.as_array_mut() {
        v.retain(|v| v["loaders"].as_array().is_some_and(|l| l.iter().any(|l| l == "fabric" || l == "neoforge")));
    }
}
fn read_index(zip: &mut ZipArchive<File>) -> Result<Index> {
    let f = zip.by_name("modrinth.index.json").map_err(|_| "This file isn't a Modrinth pack")?;
    serde_json::from_reader(f).context("The pack's file list is damaged")
}
/// The Minecraft version, the mod loader and, for NeoForge, its exact build.
fn plan(index: &Index) -> Result<(&str, Loader, Option<String>)> {
    let version = index.dependencies.get("minecraft").ok_or("The pack doesn't say which Minecraft version it needs")?;
    if let Some((_, name)) = UNSUPPORTED.iter().find(|(k, _)| index.dependencies.contains_key(*k)) {
        return Err(format!("This pack needs {name}. Glint runs Fabric and NeoForge packs."));
    }
    let Some(build) = index.dependencies.get("neoforge") else {
        return Ok((version, if index.dependencies.contains_key("fabric-loader") { Loader::Fabric } else { Loader::None }, None));
    };
    // NeoForge for 1.20.1 was still a copy of Forge, with a different installer.
    if version == "1.20.1" { return Err("Glint runs NeoForge on Minecraft 1.20.2 and later. This pack uses 1.20.1.".into()); }
    if !neoforge::sane(build) { return Err("The pack asks for an odd NeoForge version".into()); }
    Ok((version, Loader::NeoForge, Some(build.clone())))
}
fn allowed(url: &str) -> bool {
    url.strip_prefix("https://").and_then(|u| u.split('/').next()).is_some_and(|h| HOSTS.contains(&h))
}
/// The mod's page, worked out from the ids in Modrinth's download address.
fn page(url: &str) -> String {
    let p: Vec<_> = url.split('/').collect();
    match p.as_slice() {
        ["https:", "", "cdn.modrinth.com", "data", id, "versions", v, ..] => format!("https://modrinth.com/mod/{id}/version/{v}"),
        _ => url.to_string(),
    }
}

pub fn install_file(file: &Path, p: &Progress) -> Result<Instance> {
    let mut zip = ZipArchive::new(File::open(file).context("Couldn't open the pack")?).map_err(|_| "This file isn't a Modrinth pack")?;
    let index = read_index(&mut zip)?;
    let (version, loader, loader_version) = plan(&index)?;
    let inst = Instance { loader_version, ..Instance::new(&index.name, version, loader) };
    let dir = inst.dir();
    let made = fill(&mut zip, &index, &dir, p).and_then(|missing| mods::save_missing(&inst, &missing));
    if let Err(e) = made {
        // Nothing but this half-finished pack is in there yet.
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    Ok(inst)
}

fn fill(zip: &mut ZipArchive<File>, index: &Index, dir: &Path, p: &Progress) -> Result<Vec<Manual>> {
    std::fs::create_dir_all(dir).context("Couldn't create the instance folder")?;
    let files: Vec<&Entry> = index.files.iter().filter(|f| f.env.get("client").is_none_or(|c| c != "unsupported")).collect();
    let paths = files.iter().map(|f| paths::join(dir, &f.path)).collect::<Result<Vec<_>>>()?;
    p.total.store(files.len() as u64, Relaxed);
    let missing = Mutex::new(Vec::new());
    net::parallel(&files, 12, |i, f| {
        p.check()?;
        let got = f.downloads.iter().filter(|u| allowed(u)).any(|u| net::fetch_all(vec![Download {
            url: u.clone(), path: paths[i].clone(), sha1: f.hashes.get("sha1").cloned(), size: f.file_size,
        }], &Progress::default()).is_ok());
        if !got {
            let name = f.path.rsplit('/').next().unwrap_or("").to_string();
            missing.lock().unwrap().push(Manual {
                title: name.clone(), file: name, reason: "The download failed".into(),
                page: f.downloads.first().map(|u| page(u)).unwrap_or_default(),
            });
        }
        p.done.fetch_add(1, Relaxed);
        Ok(())
    })?;
    // Client settings are copied second, because they replace the shared ones.
    for prefix in ["overrides/", "client-overrides/"] {
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).context("Couldn't read the pack")?;
            let name = f.name().context("Couldn't read the pack")?.to_string();
            let Some(rel) = name.strip_prefix(prefix).filter(|r| !r.is_empty() && !r.ends_with('/')) else { continue };
            let to = paths::join(dir, rel)?;
            if let Some(d) = to.parent() { std::fs::create_dir_all(d).context("Couldn't create a folder")?; }
            let mut out = File::create(&to).context("Couldn't copy the pack's settings")?;
            std::io::copy(&mut f, &mut out).context("Couldn't copy the pack's settings")?;
        }
    }
    Ok(missing.into_inner().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn index(deps: &str) -> Index { serde_json::from_str(&format!(r#"{{"name":"P","files":[],"dependencies":{deps}}}"#)).unwrap() }
    #[test]
    fn packs_name_their_loader() {
        assert_eq!(plan(&index(r#"{"minecraft":"26.4.1","fabric-loader":"0.20.1"}"#)).unwrap(), ("26.4.1", Loader::Fabric, None));
        assert_eq!(plan(&index(r#"{"minecraft":"1.21.1","neoforge":"21.1.9"}"#)).unwrap(), ("1.21.1", Loader::NeoForge, Some("21.1.9".into())));
        assert!(plan(&index(r#"{"minecraft":"1.20.1","forge":"47"}"#)).unwrap_err().contains("needs Forge"));
        assert!(plan(&index(r#"{"minecraft":"1.21.1","neoforge":"../../x"}"#)).is_err());
        assert!(plan(&index("{}")).is_err());
    }
    #[test]
    fn forge_builds_are_skipped() {
        let mut v = serde_json::json!([{"id": "a", "loaders": ["forge"]}, {"id": "b", "loaders": ["neoforge"]}, {"id": "c"}]);
        keep_supported(&mut v);
        assert_eq!(v, serde_json::json!([{"id": "b", "loaders": ["neoforge"]}]));
    }
    #[test]
    fn hosts_and_pages() {
        assert!(allowed("https://cdn.modrinth.com/data/A/versions/B/x.jar"));
        assert!(!allowed("https://cdn.modrinth.com.evil.example/x.jar") && !allowed("http://github.com/x"));
        assert_eq!(page("https://cdn.modrinth.com/data/A/versions/B/x.jar"), "https://modrinth.com/mod/A/version/B");
    }
    /// Needs the network: `GLINT_HOME=<empty folder> GLINT_PACK=<file> cargo test pack_file -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn pack_file() {
        let i = install_file(Path::new(&std::env::var("GLINT_PACK").unwrap()), &Progress::default()).unwrap();
        println!("{i:?}\nmissing: {:?}", mods::missing(&i));
    }
}
