//! Shapes of the JSON published by Mojang, Fabric and NeoForge.
use super::{Context, Result, config::Loader, neoforge, net, paths};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const FABRIC: &str = "https://meta.fabricmc.net/v2/versions";
pub const JAVA: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

#[derive(Clone, Deserialize, Serialize)]
pub struct Manifest {
    pub latest: Latest,
    pub versions: Vec<Entry>,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct Latest {
    pub release: String,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub sha1: String,
    pub release_time: String,
}

#[derive(Clone)]
pub struct Catalog {
    pub manifest: Manifest,
    fabric: HashSet<String>,
    neoforge: HashMap<String, String>,
}

#[derive(Deserialize, Serialize)]
struct FabricGame { version: String }

impl Catalog {
    pub fn supports(&self, loader: Loader, version: &str) -> bool {
        match loader {
            Loader::None => true,
            Loader::Fabric => self.fabric.contains(version),
            Loader::NeoForge => self.neoforge.contains_key(version),
        }
    }
    fn files() -> [std::path::PathBuf; 3] {
        ["manifest.json", "fabric.json", "neoforge.json"].map(|f| paths::meta().join(f))
    }
    /// The list from the last run, so the window has something to show at once.
    pub fn cached() -> Option<Self> {
        let [m, f, n] = Self::files().map(|p| std::fs::read(p).ok());
        Self::parse(&m?, &f?, n.as_deref()).ok()
    }
    pub fn fetch() -> Result<Self> {
        let (m, f, n) = std::thread::scope(|s| {
            let f = s.spawn(|| net::get_bytes(&format!("{FABRIC}/game")));
            let n = s.spawn(|| net::get_bytes(neoforge::VERSIONS));
            (net::get_bytes(MANIFEST), f.join().unwrap(), n.join().unwrap())
        });
        let (m, f) = (m?, f?);
        let [mp, fp, np] = Self::files();
        // NeoForge's server being down shouldn't hide everyone else's versions.
        if let Ok(n) = &n && neoforge::parse_versions(n).is_ok() { paths::write(&np, n)?; }
        let c = Self::parse(&m, &f, std::fs::read(&np).ok().as_deref())?;
        paths::write(&mp, &m)?;
        paths::write(&fp, &f)?;
        Ok(c)
    }
    fn parse(m: &[u8], f: &[u8], n: Option<&[u8]>) -> Result<Self> {
        let games: Vec<FabricGame> = serde_json::from_slice(f).context("Fabric's version list")?;
        Ok(Self {
            manifest: serde_json::from_slice(m).context("Minecraft's version list")?,
            fabric: games.into_iter().map(|g| g.version).collect(),
            neoforge: n.and_then(|n| neoforge::parse_versions(n).ok()).unwrap_or_default(),
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub main_class: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub arguments: Arguments,
    pub minecraft_arguments: Option<String>,
    pub asset_index: Artifact,
    pub assets: String,
    pub downloads: HashMap<String, Artifact>,
    pub java_version: Option<JavaVersion>,
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub logging: HashMap<String, Logging>,
}
/// What a mod loader adds to a Minecraft version.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub main_class: String,
    #[serde(default)]
    pub arguments: Arguments,
    pub libraries: Vec<Library>,
}
#[derive(Deserialize, Default)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
}
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Ruled { rules: Vec<Rule>, value: OneOrMany },
}
#[derive(Deserialize, Clone)]
#[serde(untagged)]
pub enum OneOrMany { One(String), Many(Vec<String>) }

#[derive(Deserialize, Clone)]
pub struct Artifact {
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub path: Option<String>,
    pub id: Option<String>,
}
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion { pub component: String, pub major_version: u32 }
#[derive(Deserialize)]
pub struct Logging { pub argument: String, pub file: Artifact }

#[derive(Deserialize, Clone)]
pub struct Library {
    pub name: String,
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub natives: HashMap<String, String>,
    pub url: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}
#[derive(Deserialize, Clone)]
pub struct LibraryDownloads {
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: HashMap<String, Artifact>,
}
#[derive(Deserialize, Clone)]
pub struct Rule {
    pub action: String,
    pub os: Option<Os>,
    pub features: Option<BTreeMap<String, bool>>,
}
#[derive(Deserialize, Clone)]
pub struct Os { pub name: Option<String>, pub arch: Option<String> }

/// Mojang's name for this system.
pub const OS: &str = if cfg!(target_os = "macos") { "osx" } else if cfg!(windows) { "windows" } else { "linux" };

/// Mojang's rule lists: the last matching rule wins, and no rules means yes.
pub fn allowed(rules: &[Rule]) -> bool {
    let mut ok = rules.is_empty();
    for r in rules {
        let os = r.os.as_ref().is_none_or(|o| {
            o.name.as_deref().is_none_or(|n| n == OS) && o.arch.as_deref().is_none_or(|a| a != "x86")
        });
        // Demo mode, custom resolution and quick play are all features we never ask for.
        let features = r.features.as_ref().is_none_or(|f| f.values().all(|v| !v));
        if os && features {
            ok = r.action == "allow";
        }
    }
    ok
}

pub fn flatten(args: &[Argument]) -> Vec<String> {
    args.iter()
        .flat_map(|a| match a {
            Argument::Plain(s) => vec![s.clone()],
            Argument::Ruled { rules, value } if allowed(rules) => match value {
                OneOrMany::One(s) => vec![s.clone()],
                OneOrMany::Many(v) => v.clone(),
            },
            _ => vec![],
        })
        .collect()
}

/// `group:artifact:version[:classifier][@extension]` → its place in a Maven repository.
pub fn maven_path(name: &str) -> Option<String> {
    let (name, ext) = name.split_once('@').unwrap_or((name, "jar"));
    let mut it = name.split(':');
    let (g, a, v) = (it.next()?, it.next()?, it.next()?);
    let c = it.next().map(|c| format!("-{c}")).unwrap_or_default();
    Some(format!("{}/{a}/{v}/{a}-{v}{c}.{ext}", g.replace('.', "/")))
}

/// Identity without the version, so a mod loader's libraries can replace Minecraft's.
pub fn library_key(name: &str) -> String {
    let p: Vec<_> = name.split(':').collect();
    format!("{}:{}:{}", p[0], p.get(1).unwrap_or(&""), p.get(3).unwrap_or(&""))
}

#[derive(Deserialize)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
    #[serde(default)]
    pub map_to_resources: bool,
}
#[derive(Deserialize)]
pub struct AssetObject { pub hash: String, pub size: u64 }

#[derive(Deserialize)]
pub struct JavaRelease { pub manifest: Artifact }
#[derive(Deserialize)]
pub struct JavaFiles { pub files: BTreeMap<String, JavaFile> }
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum JavaFile {
    File { #[serde(default)] executable: bool, downloads: HashMap<String, Artifact> },
    Directory,
    Link { target: String },
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maven() {
        assert_eq!(maven_path("a.b:c:1").unwrap(), "a/b/c/1/c-1.jar");
        assert_eq!(maven_path("a.b:c:1:natives-macos").unwrap(), "a/b/c/1/c-1-natives-macos.jar");
    }
    #[test]
    fn rules() {
        let r = |s: &str| serde_json::from_str::<Vec<Rule>>(s).unwrap();
        assert!(allowed(&[]));
        assert!(allowed(&r(&format!(r#"[{{"action":"allow","os":{{"name":"{OS}"}}}}]"#))));
        assert!(!allowed(&r(r#"[{"action":"allow","os":{"name":"solaris"}}]"#)));
        assert!(!allowed(&r(&format!(r#"[{{"action":"allow"}},{{"action":"disallow","os":{{"name":"{OS}"}}}}]"#))));
        assert!(!allowed(&r(r#"[{"action":"allow","features":{"is_demo_user":true}}]"#)));
    }
}
