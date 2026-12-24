//! Finds and installs mods from Modrinth.
use super::{Context, Result, config::{Instance, Loader}, neoforge::manifest, net::{self, Download, Progress}, paths};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::{BTreeMap, HashSet}, path::{Path, PathBuf}, sync::Mutex};

const MODRINTH: &str = "https://api.modrinth.com/v2";

#[derive(Clone, Debug)]
pub struct Hit {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub author: String,
    pub downloads: u64,
    pub icon: Option<String>,
    pub page: String,
}

/// One downloadable build of a mod.
#[derive(Debug, PartialEq)]
pub(super) struct Build { pub url: Option<String>, pub name: String, pub sha1: Option<String>, pub size: Option<u64>, needs: Vec<String>, pub page: String }

/// A mod the person has to fetch in the browser, and why.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manual { pub title: String, pub page: String, pub reason: String, #[serde(default)] pub file: String }

pub(super) fn ask(path: &str, query: &[(&str, &str)]) -> Result<Value> {
    let mut r = net::agent().get(format!("{MODRINTH}{path}")).config().http_status_as_error(false).build();
    for (k, v) in query { r = r.query(k, v); }
    let mut res = r.call().context("Couldn't reach Modrinth")?;
    match res.status().as_u16() {
        200 => res.body_mut().read_json().context("Unexpected answer from Modrinth"),
        404 => Err("This mod is no longer on Modrinth".into()),
        429 => Err("Modrinth is limiting requests. Wait a minute and try again.".into()),
        s => Err(format!("Modrinth answered with status {s}")),
    }
}

// ---- Search

pub fn search(text: &str, i: &Instance) -> Result<Vec<Hit>> {
    let facets = serde_json::json!([[format!("categories:{}", i.loader.id())], [format!("versions:{}", i.version)], ["project_type:mod"]]).to_string();
    let order = if text.is_empty() { "downloads" } else { "relevance" };
    Ok(hits(&ask("/search", &[("query", text), ("facets", &facets), ("index", order), ("limit", "40")])?))
}
pub(super) fn s(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }
fn https(v: &Value) -> Option<String> { v.as_str().filter(|u| u.starts_with("https://")).map(Into::into) }
fn list(v: &Value) -> impl Iterator<Item = &Value> { v.as_array().into_iter().flatten() }

pub(super) fn hits(v: &Value) -> Vec<Hit> {
    list(&v["hits"]).map(|h| Hit {
        id: s(&h["project_id"]), title: s(&h["title"]), summary: s(&h["description"]),
        author: s(&h["author"]), downloads: h["downloads"].as_u64().unwrap_or(0), icon: https(&h["icon_url"]),
        page: format!("https://modrinth.com/{}/{}", if h["project_type"] == "modpack" { "modpack" } else { "mod" }, s(&h["slug"])),
    }).collect()
}
// ---- Choosing a file

pub(super) fn build(v: &Value, page: &str) -> Option<Build> {
    let versions: Vec<_> = list(v).collect();
    let v = versions.iter().find(|v| v["version_type"] == "release").or(versions.first())?;
    let f = list(&v["files"]).find(|f| f["primary"] == true).or_else(|| v["files"].get(0))?;
    Some(Build {
        url: https(&f["url"]), name: s(&f["filename"]), sha1: f["hashes"]["sha1"].as_str().map(Into::into), size: f["size"].as_u64(),
        needs: list(&v["dependencies"]).filter(|d| d["dependency_type"] == "required").filter_map(|d| d["project_id"].as_str().map(Into::into)).collect(),
        page: format!("{page}/version/{}", s(&v["id"])),
    })
}
fn find(id: &str, i: &Instance) -> Result<(String, String, Option<Build>)> {
    let p = ask(&format!("/project/{id}"), &[])?;
    let page = format!("https://modrinth.com/mod/{}", s(&p["slug"]));
    let games = serde_json::json!([i.version]).to_string();
    let loaders = serde_json::json!([i.loader.id()]).to_string();
    let v = ask(&format!("/project/{id}/version"), &[("loaders", &loaders), ("game_versions", &games)])?;
    Ok((s(&p["title"]), page.clone(), build(&v, &page)))
}

// ---- Installing

/// Remembers which project a file came from, so search results can show it as installed.
#[derive(Serialize, Deserialize, Clone)]
struct Record { title: String, file: String }
type Records = BTreeMap<String, Record>;
static RECORDS: Mutex<()> = Mutex::new(());
fn records_path(i: &Instance) -> PathBuf { paths::meta().join("mods").join(format!("{}.json", i.id)) }
fn records(i: &Instance) -> Records {
    std::fs::read(records_path(i)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn remember(i: &Instance, key: &str, r: Record) -> Result<()> {
    let _guard = RECORDS.lock().unwrap();
    let mut all = records(i);
    all.insert(key.into(), r);
    paths::write(&records_path(i), &serde_json::to_vec_pretty(&all).unwrap())
}
fn present(dir: &Path, file: &str) -> bool { dir.join(file).exists() || dir.join(format!("{file}.disabled")).exists() }
/// Keys of the mods that came from a search and are still in the folder.
pub fn installed_keys(i: &Instance) -> HashSet<String> {
    let dir = i.mods();
    records(i).into_iter().filter(|(_, r)| present(&dir, &r.file)).map(|(k, _)| k).collect()
}

/// The file a mod from a search was saved as, if it is still in the folder.
pub(super) fn installed_file(i: &Instance, id: &str) -> Option<String> {
    records(i).remove(id).map(|r| r.file).filter(|f| present(&i.mods(), f))
}

/// Installs a mod and whatever it requires. Anything that can't be downloaded comes back as a link.
pub fn install(hit: &Hit, i: &Instance) -> Vec<Manual> {
    let version = i.version.as_str();
    let mut manual = Vec::new();
    let mut seen = HashSet::from([hit.id.clone()]);
    let mut queue = vec![(hit.id.clone(), hit.title.clone(), hit.page.clone())];
    let have = installed_keys(i);
    while let Some((id, title, page)) = queue.pop() {
        if id != hit.id && have.contains(&id) { continue; }
        let (title, page, found) = match find(&id, i) {
            Ok(x) => x,
            Err(reason) => { manual.push(Manual { title, page, reason, file: String::new() }); continue; }
        };
        let Some(b) = found else {
            manual.push(Manual { reason: format!("No {} file for Minecraft {version}", i.loader.name()), title, page, file: String::new() });
            continue;
        };
        for n in &b.needs {
            if seen.insert(n.clone()) {
                let page = format!("https://modrinth.com/mod/{n}");
                queue.push((n.clone(), format!("A mod {title} needs"), page));
            }
        }
        if let Err(reason) = fetch(&b, &i.mods()).and_then(|_| remember(i, &id, Record { title: title.clone(), file: b.name.clone() })) {
            manual.push(Manual { title, page: b.page, reason, file: b.name });
        }
    }
    manual
}
fn fetch(b: &Build, dir: &Path) -> Result<()> {
    let url = b.url.clone().ok_or("Modrinth has no download for this file")?;
    if !b.name.ends_with(".jar") { return Err("The file isn't a mod".into()); }
    let path = paths::join(dir, &b.name)?;
    net::fetch_all(vec![Download { url, path, sha1: b.sha1.clone(), size: b.size }], &Progress::default())
        .map_err(|_| "The download failed".into())
}

// ---- The mods folder

#[derive(Clone, Debug, PartialEq)]
pub struct Local { pub title: String, pub detail: String, pub file: PathBuf, pub enabled: bool }

pub fn local(i: &Instance) -> Vec<Local> {
    // Some libraries don't name themselves, so fall back to the title from Modrinth.
    let titles: BTreeMap<String, String> = records(i).into_values().map(|r| (r.file, r.title)).collect();
    let mut out: Vec<Local> = std::fs::read_dir(i.mods()).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        let enabled = name.ends_with(".jar");
        if !enabled && !name.ends_with(".jar.disabled") { return None; }
        let about = describe(&e.path(), i.loader);
        let base = name.trim_end_matches(".disabled");
        let own = about.as_ref().map(|a| a.0.clone()).filter(|t| Some(t.as_str()) != base.strip_suffix(".jar"));
        Some(Local {
            title: own.or_else(|| titles.get(base).cloned()).unwrap_or(base.into()),
            detail: about.map_or(format!("Not a {} mod", i.loader.name()), |a| a.1), file: e.path(), enabled,
        })
    }).collect();
    out.sort_by_key(|m| m.title.to_lowercase());
    out
}
/// Name and version from the mod's own description, if it is made for `loader`.
fn describe(jar: &Path, loader: Loader) -> Option<(String, String)> {
    if loader == Loader::NeoForge { return describe_neoforge(jar); }
    let mut zip = zip::ZipArchive::new(std::fs::File::open(jar).ok()?).ok()?;
    let mut text = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("fabric.mod.json").ok()?, &mut text).ok()?;
    // Some mods put raw line breaks inside strings, which Fabric accepts and JSON doesn't.
    let v: Value = serde_json::from_str(&text.replace(['\n', '\r', '\t'], " ")).ok()?;
    let id = s(&v["id"]);
    Some((v["name"].as_str().map_or(id, Into::into), s(&v["version"])))
}
fn describe_neoforge(jar: &Path) -> Option<(String, String)> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(jar).ok()?).ok()?;
    let mut text = String::new();
    // The second name was used until Minecraft 1.20.4.
    for name in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Ok(mut f) = zip.by_name(name) && std::io::Read::read_to_string(&mut f, &mut text).is_ok() { break; }
    }
    let version = || manifest(jar, "Implementation-Version").unwrap_or_default();
    match toml_mod(&text) {
        Some((name, v)) => Some((name, if v.contains("${") { version() } else { v })),
        // Libraries such as Kotlin for Forge only say what they are in the manifest.
        None => manifest(jar, "FMLModType").map(|_| (jar.file_stem().unwrap_or_default().to_string_lossy().into_owned(), version())),
    }
}
/// `displayName` and `version` of the first `[[mods]]` entry.
fn toml_mod(text: &str) -> Option<(String, String)> {
    let mut lines = text.lines().map(str::trim).skip_while(|l| !l.starts_with("[[mods]]"));
    lines.next()?;
    let mut found = BTreeMap::new();
    for l in lines.take_while(|l| !l.starts_with('[')) {
        let Some((k, v)) = l.split_once('=') else { continue };
        let v = v.trim();
        let Some(q) = v.chars().next().filter(|c| "\"'".contains(*c)) else { continue };
        if let Some(v) = v[1..].split(q).next() { found.entry(k.trim().trim_matches('"')).or_insert(v.to_string()); }
    }
    let name = found.get("displayName").or(found.get("modId"))?.clone();
    Some((name, found.get("version").cloned().unwrap_or_default()))
}
pub fn set_enabled(m: &Local, on: bool) -> Result<()> {
    let name = m.file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let base = name.trim_end_matches(".disabled");
    let to = m.file.with_file_name(if on { base.into() } else { format!("{base}.disabled") });
    if to != m.file && to.exists() { return Err(format!("{base} is in the folder twice")); }
    std::fs::rename(&m.file, to).context("Couldn't rename the mod")
}
/// Copies a jar the person downloaded themselves.
pub fn add_file(from: &Path, i: &Instance) -> Result<()> { copy_mod(from, &i.mods(), i.loader) }
fn copy_mod(from: &Path, dir: &Path, loader: Loader) -> Result<()> {
    let name = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if describe(from, loader).is_none() { return Err(format!("{name} isn't a {} mod", loader.name())); }
    std::fs::create_dir_all(dir).context("Couldn't create the mods folder")?;
    std::fs::copy(from, paths::join(dir, &name)?).map(drop).context("Couldn't copy the mod")
}

/// Pack files that failed to download and still aren't in the mods folder.
pub fn missing(i: &Instance) -> Vec<Manual> {
    let all: Vec<Manual> = std::fs::read(missing_path(i)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let dir = i.mods();
    all.into_iter().filter(|m| !present(&dir, &m.file)).collect()
}
/// Adds to the list of files to fetch by hand.
pub(super) fn add_missing(i: &Instance, more: &[Manual]) -> Result<()> {
    if more.is_empty() { return Ok(()); }
    let mut all = missing(i);
    all.retain(|m| more.iter().all(|n| n.file != m.file));
    all.extend_from_slice(more);
    save_missing(i, &all)
}
pub fn save_missing(i: &Instance, m: &[Manual]) -> Result<()> {
    if m.is_empty() { return Ok(()); }
    paths::write(&missing_path(i), &serde_json::to_vec_pretty(m).unwrap())
}
/// Drops what is remembered about a deleted instance, since a later one can get the same id.
pub fn forget(i: &Instance) {
    super::boost::forget(i);
    let _ = std::fs::remove_file(records_path(i));
    let _ = std::fs::remove_file(missing_path(i));
}
fn missing_path(i: &Instance) -> PathBuf { paths::meta().join("mods").join(format!("{}.missing.json", i.id)) }

pub fn icon_path(url: &str) -> PathBuf {
    use sha1::Digest;
    paths::root().join("cache/icons").join(net::hex(&sha1::Sha1::digest(url)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn takes_the_primary_file() {
        let v = json!([{"id": "V", "version_type": "release", "dependencies": [{"project_id": "P", "dependency_type": "required"}, {"project_id": "O", "dependency_type": "optional"}],
            "files": [{"url": "https://a/s.jar", "filename": "s.jar", "primary": false}, {"url": "https://a/m.jar", "filename": "m.jar", "primary": true, "hashes": {"sha1": "ff"}}]}]);
        let b = build(&v, "p").unwrap();
        assert_eq!((b.name.as_str(), b.needs, b.page.as_str()), ("m.jar", vec!["P".to_string()], "p/version/V"));
        assert!(build(&json!([]), "p").is_none());
    }
    /// `GLINT_JAR=<NeoForge mod> cargo test real_jar -- --ignored`
    #[test]
    #[ignore]
    fn real_jar() {
        let jar = PathBuf::from(std::env::var("GLINT_JAR").unwrap());
        let dir = std::env::temp_dir().join(format!("glint-jar-{}", std::process::id()));
        let (right, wrong) = (copy_mod(&jar, &dir, Loader::NeoForge), copy_mod(&jar, &dir.join("f"), Loader::Fabric));
        let copied = dir.join(jar.file_name().unwrap()).exists();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(right.is_ok() && copied && wrong.is_err());
    }
    #[test]
    fn only_mods_for_the_loader_are_added() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("glint-mods-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let jar = dir.join("a.jar");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&jar).unwrap());
        z.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(br#"{"id":"a","name":"A","version":"1"}"#).unwrap();
        z.finish().unwrap();
        let mods = dir.join("mods");
        let wrong = copy_mod(&jar, &mods, Loader::NeoForge);
        let empty = !mods.exists();
        let right = copy_mod(&jar, &mods, Loader::Fabric);
        let same = std::fs::read(mods.join("a.jar")).ok() == std::fs::read(&jar).ok();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(wrong.unwrap_err(), "a.jar isn't a NeoForge mod");
        assert!(empty && right.is_ok() && same);
    }
    #[test]
    fn reads_neoforge_descriptions() {
        let t = "modLoader = \"javafml\"\n[[mods]] # one\n  modId=\"jei\"\nversion = \"${file.jarVersion}\" # x\ndisplayName='Just Enough Items'\ndescription=\'\'\'\nversion = no\n\'\'\'\n[[dependencies.jei]]\nmodId=\"minecraft\"";
        assert_eq!(toml_mod(t).unwrap(), ("Just Enough Items".into(), "${file.jarVersion}".into()));
        assert!(toml_mod("modLoader = \"javafml\"").is_none());
    }
    #[test]
    fn a_file_without_a_link_is_an_error() {
        let b = Build { url: None, name: "x.jar".into(), sha1: None, size: None, needs: vec![], page: "p".into() };
        assert_eq!(fetch(&b, Path::new("/nowhere")).unwrap_err(), "Modrinth has no download for this file");
    }
}
