//! Installs NeoForge. Its installer jar lists libraries to download and a few Java programs that
//! patch Minecraft. They run here directly, so NeoForge's own installer window never opens.
use super::{Context, Result, meta::{Library, Profile, maven_path}, net::{self, Download, Progress}, paths};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::HashMap, fs::File, path::{Path, PathBuf}, process::Stdio, time::Duration};
use zip::ZipArchive;

pub const VERSIONS: &str = "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge";
const MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";

/// Minecraft version to the NeoForge build to use: the newest stable one, or the newest beta if there is no other.
pub fn parse_versions(json: &[u8]) -> Result<HashMap<String, String>> {
    #[derive(Deserialize)]
    struct List { versions: Vec<String> }
    let list: List = serde_json::from_slice(json).context("NeoForge's version list")?;
    let mut out: HashMap<String, String> = HashMap::new();
    for v in list.versions {
        let Some(mc) = minecraft_for(&v) else { continue };
        let beta = v.contains("-beta");
        if !beta || out.get(&mc).is_none_or(|old| old.contains("-beta")) { out.insert(mc, v); }
    }
    Ok(out)
}
/// `21.1.268` is for Minecraft 1.21.1 and `26.4.1.5-beta` for 26.4.1. Snapshot builds give nothing.
fn minecraft_for(v: &str) -> Option<String> {
    if v.contains('+') || v.contains("alpha") { return None; }
    let n: Vec<u32> = v.split('-').next()?.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    match n[..] {
        [a @ 20..26, 0, _] => Some(format!("1.{a}")),
        [a @ 20..26, b, _] => Some(format!("1.{a}.{b}")),
        [a @ 26..=u32::MAX, b, 0, _] => Some(format!("{a}.{b}")),
        [a @ 26..=u32::MAX, b, c, _] => Some(format!("{a}.{b}.{c}")),
        _ => None,
    }
}
pub fn newest(minecraft: &str) -> Result<String> {
    parse_versions(&net::get_bytes(VERSIONS)?)?.remove(minecraft)
        .ok_or_else(|| format!("NeoForge doesn't support Minecraft {minecraft}"))
}
/// The version ends up in file names and addresses, so only plain characters are let through.
pub fn sane(v: &str) -> bool {
    !v.is_empty() && !v.contains("..") && v.bytes().all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b))
}

#[derive(Deserialize)]
struct Steps { data: HashMap<String, Sides>, processors: Vec<Step>, libraries: Vec<Library> }
#[derive(Deserialize)]
struct Sides { client: String }
#[derive(Deserialize)]
struct Step { #[serde(default)] sides: Vec<String>, jar: String, classpath: Vec<String>, args: Vec<String> }

pub struct Setup { version: String, installer: PathBuf, steps: Steps }

/// A file the steps produced.
#[derive(Serialize, Deserialize)]
struct Made { path: PathBuf, size: u64, sha1: String }

fn read<T: DeserializeOwned>(zip: &mut ZipArchive<File>, name: &str) -> Result<T> {
    serde_json::from_reader(zip.by_name(name).context("NeoForge's installer is incomplete")?).context("NeoForge's installer")
}
fn library(name: &str) -> Result<PathBuf> {
    paths::join(&paths::libraries(), &maven_path(name).ok_or_else(|| format!("Odd library name: {name}"))?)
}

pub fn fetch(version: &str) -> Result<(Profile, Setup)> {
    if !sane(version) { return Err(format!("Odd NeoForge version: {version}")); }
    let url = format!("{MAVEN}/{version}/neoforge-{version}-installer.jar");
    let installer = paths::root().join("cache/neoforge").join(format!("{version}.jar"));
    let sha1 = String::from_utf8_lossy(&net::get_bytes(&format!("{url}.sha1"))?).trim().to_string();
    net::fetch_all(vec![Download { url, path: installer.clone(), sha1: Some(sha1), size: None }], &Progress::default())?;
    let mut zip = ZipArchive::new(File::open(&installer).context("NeoForge's installer")?).context("NeoForge's installer")?;
    let (profile, steps) = (read(&mut zip, "version.json")?, read(&mut zip, "install_profile.json")?);
    Ok((profile, Setup { version: version.into(), installer, steps }))
}

impl Setup {
    /// What the steps need. None of it goes on the game's classpath.
    pub fn libraries(&self) -> &[Library] { &self.steps.libraries }

    /// Patches Minecraft unless an earlier install already did, and returns the patched files with their sizes.
    pub fn run(&self, java: &Path, client: &Path, minecraft: &str, p: &Progress) -> Result<Vec<(PathBuf, u64)>> {
        let note = paths::meta().join("neoforge").join(format!("{}.json", self.version));
        let known: Option<Vec<Made>> = std::fs::read(&note).ok().and_then(|b| serde_json::from_slice(&b).ok());
        let made = match known.filter(|k| k.iter().all(|m| net::intact(&Download { url: String::new(), path: m.path.clone(), sha1: Some(m.sha1.clone()), size: Some(m.size) }))) {
            Some(k) => k,
            None => {
                let made = self.patch(java, client, minecraft, p)?;
                paths::write(&note, &serde_json::to_vec(&made).unwrap())?;
                made
            }
        };
        Ok(made.into_iter().map(|m| (m.path, m.size)).collect())
    }

    fn patch(&self, java: &Path, client: &Path, minecraft: &str, p: &Progress) -> Result<Vec<Made>> {
        let work = paths::root().join("cache/neoforge").join(format!("{}-{}", self.version, std::process::id()));
        std::fs::create_dir_all(&work).context("Couldn't create a folder")?;
        let result = self.patch_in(&work, java, client, minecraft, p);
        let _ = std::fs::remove_dir_all(&work);
        result
    }

    fn patch_in(&self, work: &Path, java: &Path, client: &Path, minecraft: &str, p: &Progress) -> Result<Vec<Made>> {
        let text = |p: &Path| p.to_string_lossy().into_owned();
        let mut zip = ZipArchive::new(File::open(&self.installer).context("NeoForge's installer")?).context("NeoForge's installer")?;
        let mut vars: HashMap<String, String> = [
            ("SIDE", "client".into()), ("MINECRAFT_JAR", text(client)), ("MINECRAFT_VERSION", minecraft.into()),
            ("ROOT", text(&paths::root())), ("INSTALLER", text(&self.installer)), ("LIBRARY_DIR", text(&paths::libraries())),
        ].map(|(k, v)| (k.to_string(), v)).into();
        let mut outputs = Vec::new();
        for (key, v) in &self.steps.data {
            let v = v.client.as_str();
            let value = if let Some(name) = v.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
                let path = library(name)?;
                if let Some(d) = path.parent() { std::fs::create_dir_all(d).context("Couldn't create a folder")?; }
                outputs.push(path.clone());
                text(&path)
            } else if let Some(inside) = v.strip_prefix('/') {
                let to = work.join(key.to_lowercase());
                let mut from = zip.by_name(inside).context("NeoForge's installer is incomplete")?;
                std::io::copy(&mut from, &mut File::create(&to).context("Couldn't unpack NeoForge")?).context("Couldn't unpack NeoForge")?;
                text(&to)
            } else {
                v.trim_matches('\'').to_string()
            };
            vars.insert(key.clone(), value);
        }
        for step in self.steps.processors.iter().filter(|s| s.sides.is_empty() || s.sides.iter().any(|s| s == "client")) {
            let jar = library(&step.jar)?;
            let mut classpath = vec![text(&jar)];
            for c in step.classpath.iter().filter(|c| **c != step.jar) { classpath.push(text(&library(c)?)); }
            let args = step.args.iter().map(|a| argument(a, &vars)).collect::<Result<Vec<_>>>()?;
            // Clicking the error banner opens this file, so a failure can be read there.
            let log = paths::game_log();
            if let Some(d) = log.parent() { std::fs::create_dir_all(d).context("Couldn't create the log folder")?; }
            let out = File::create(&log).context("Couldn't open the log")?;
            let err = out.try_clone().context("Couldn't open the log")?;
            let mut child = super::system::command(java).arg("-cp").arg(classpath.join(super::system::SEPARATOR)).arg(main_class(&jar)?).args(args)
                .current_dir(work).stdin(Stdio::null()).stdout(out).stderr(err).spawn().context("Couldn't start Java")?;
            let status = loop {
                if let Err(e) = p.check() { let _ = child.kill(); let _ = child.wait(); return Err(e); }
                if let Some(s) = child.try_wait().context("NeoForge's installer")? { break s; }
                std::thread::sleep(Duration::from_millis(50));
            };
            if !status.success() { return Err("NeoForge couldn't patch Minecraft".into()); }
        }
        let made: Vec<Made> = outputs.into_iter().filter(|p| p.is_file()).map(|path| {
            let bytes = std::fs::read(&path).context(path.display())?;
            use sha1::Digest;
            Ok(Made { size: bytes.len() as u64, sha1: net::hex(&sha1::Sha1::digest(&bytes)), path })
        }).collect::<Result<_>>()?;
        if !vars.get("PATCHED").is_some_and(|p| Path::new(p).is_file()) { return Err("NeoForge couldn't patch Minecraft".into()); }
        Ok(made)
    }
}

/// `[group:name:version]` is a library's path and `{NAME}` a value from the installer.
fn argument(a: &str, vars: &HashMap<String, String>) -> Result<String> {
    if let Some(name) = a.strip_prefix('[').and_then(|a| a.strip_suffix(']')) {
        return library(name).map(|p| p.to_string_lossy().into_owned());
    }
    let (mut out, mut rest) = (String::new(), a);
    while let Some((before, tail)) = rest.split_once('{') {
        let (key, after) = tail.split_once('}').ok_or_else(|| format!("Odd NeoForge argument: {a}"))?;
        out += before;
        out += vars.get(key).ok_or_else(|| format!("NeoForge's installer needs an unknown value: {key}"))?;
        rest = after;
    }
    Ok(out + rest)
}
fn main_class(jar: &Path) -> Result<String> {
    manifest(jar, "Main-Class").ok_or_else(|| format!("{} has no program in it", jar.display()))
}
/// One line of a jar's manifest.
pub fn manifest(jar: &Path, key: &str) -> Option<String> {
    let mut zip = ZipArchive::new(File::open(jar).ok()?).ok()?;
    let mut text = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("META-INF/MANIFEST.MF").ok()?, &mut text).ok()?;
    // Long values continue on lines that start with a space.
    let text = text.replace("\r\n", "\n").replace("\n ", "");
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':').map(|v| v.trim().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_match_minecraft() {
        let v = parse_versions(br#"{"versions":["0.25w14craftmine.5-beta","20.2.1-beta","20.2.93","21.0.167","21.1.267","21.1.268","21.1.269-beta","26.1.0.0-alpha.1+snapshot-1","26.4.0.34-beta","26.4.1.4-beta","26.4.1.5-beta"]}"#).unwrap();
        let get = |k: &str| v.get(k).map(String::as_str);
        assert_eq!((get("1.20.2"), get("1.21"), get("1.21.1")), (Some("20.2.93"), Some("21.0.167"), Some("21.1.268")));
        assert_eq!((get("26.4"), get("26.4.1"), get("26.1")), (Some("26.4.0.34-beta"), Some("26.4.1.5-beta"), None));
        assert_eq!(v.len(), 5);
    }
    #[test]
    fn arguments_are_filled_in() {
        let vars = [("A".to_string(), "x".to_string())].into();
        assert_eq!(argument("{A}/b/{A}", &vars).unwrap(), "x/b/x");
        assert!(argument("[a.b:c:1:d@zip]", &vars).unwrap().ends_with("libraries/a/b/c/1/c-1-d.zip"));
        assert!(argument("{B}", &vars).is_err());
        assert!(sane("21.1.268") && !sane("../x") && !sane("1/2") && !sane(""));
    }
}
