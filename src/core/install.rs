//! Turns "26.4.1 with Fabric" into files on disk plus a saved recipe for starting it.
use super::{Context, Result, config::{Instance, Loader}, meta::*, neoforge, net::{self, Download, Progress}, paths, system};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}};

/// Everything needed to start the game without touching the network again.
#[derive(Serialize, Deserialize, Clone)]
pub struct Recipe {
    pub java: PathBuf,
    pub main_class: String,
    pub classpath: Vec<(PathBuf, u64)>,
    /// NeoForge's patched copy of Minecraft, which it finds by itself.
    #[serde(default)]
    pub patched: Vec<(PathBuf, u64)>,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
    pub assets_root: PathBuf,
    pub asset_index: String,
    pub natives: PathBuf,
    pub kind: String,
}

pub fn key(i: &Instance) -> String {
    let pinned = i.loader_version.as_ref().map(|v| format!("-{v}")).unwrap_or_default();
    format!("{}-{}{pinned}", i.version, i.loader.id())
}
fn recipe_path(i: &Instance) -> PathBuf {
    paths::meta().join("ready").join(key(i) + ".json")
}

/// The saved recipe, provided the files it names are still there at full size.
pub fn ready(i: &Instance) -> Option<Recipe> {
    let r: Recipe = serde_json::from_slice(&std::fs::read(recipe_path(i)).ok()?).ok()?;
    let whole = r.java.exists()
        && r.classpath.iter().chain(&r.patched).all(|(p, size)| std::fs::metadata(p).is_ok_and(|m| m.len() == *size));
    whole.then_some(r)
}
pub fn is_installed(i: &Instance) -> bool {
    recipe_path(i).exists()
}
/// Drops the recipe, so the next start re-checks every file and picks up the newest mod loader.
pub fn forget(i: &Instance) {
    let _ = std::fs::remove_file(recipe_path(i));
}

/// `allow_java` is given the Java version and its download size in MB, and is only called
/// when that Java isn't installed yet. Returning false cancels before anything is downloaded.
pub fn install(entry: &Entry, inst: &Instance, p: &Progress, allow_java: &dyn Fn(u32, u64) -> bool) -> Result<Recipe> {
    let id = &entry.id;
    let dir = paths::meta().join("versions");
    let (version, (profile, neoforge)) = std::thread::scope(|s| {
        let extra = s.spawn(|| Ok::<_, String>(match inst.loader {
            Loader::None => (None, None),
            Loader::Fabric => (Some(fabric_profile(id)?), None),
            Loader::NeoForge => {
                let v = inst.loader_version.clone().map_or_else(|| neoforge::newest(id), Ok)?;
                let (p, n) = neoforge::fetch(&v)?;
                (Some(p), Some(n))
            }
        }));
        let v = net::cached_json::<Version>(&entry.url, &paths::join(&dir, &format!("{id}.json"))?, Some(&entry.sha1));
        Ok::<_, String>((v?, extra.join().unwrap()?))
    })?;
    p.check()?;

    let mut libs: Vec<Library> = Vec::new();
    let mut seen = HashSet::new();
    let extra = profile.iter().flat_map(|f| &f.libraries);
    for l in extra.chain(&version.libraries).filter(|l| allowed(&l.rules)) {
        // Mojang lists old native bundles under the same name as their jar.
        if seen.insert((library_key(&l.name), !l.natives.is_empty(), l.downloads.as_ref().is_some_and(|d| d.artifact.is_some()))) {
            libs.push(l.clone());
        }
    }

    let java_version = version.java_version.clone()
        .unwrap_or(JavaVersion { component: "jre-legacy".into(), major_version: 8 });
    let releases: HashMap<String, HashMap<String, Vec<JavaRelease>>> = net::get_json(JAVA)?;
    let release = |os: &str| releases.get(os)?.get(&java_version.component)?.first();
    let system = System::pick(&libs, |os| release(os).is_some(), id)?;
    let java_release = release(system.java)
        .ok_or_else(|| format!("Mojang has no Java for Minecraft {id} on this computer"))?;
    let java_dir = paths::root().join("java").join(format!("{}-{}", java_version.component, system.arch));
    let java_files: JavaFiles = net::get_json(&java_release.manifest.url)?;
    if !has_java(&java_dir, &java_files) {
        let bytes: u64 = java_files.files.values().filter_map(|f| match f {
            JavaFile::File { downloads, .. } => downloads.get("raw")?.size,
            _ => None,
        }).sum();
        if !allow_java(java_version.major_version, bytes.div_ceil(1_000_000)) { return Err(net::CANCELLED.into()); }
    }

    let names: HashSet<String> = libs.iter().map(|l| l.name.clone()).collect();
    libs.retain(|l| system.wants(&l.name, &names));

    let mut files = Vec::new();
    let mut classpath = Vec::new();
    let mut native_jars = Vec::new();
    for l in &libs {
        if let Some(d) = library_file(l)? {
            classpath.push(d.path.clone());
            files.push(d);
        }
        if let Some(c) = l.natives.get(OS)
            && let Some(a) = l.downloads.as_ref().and_then(|d| d.classifiers.get(&c.replace("${arch}", "64")))
        {
            let d = download(a, &paths::libraries())?;
            native_jars.push(d.path.clone());
            files.push(d);
        }
    }
    for l in neoforge.iter().flat_map(|n| n.libraries()) {
        files.extend(library_file(l)?);
    }
    let client = version.downloads.get("client").ok_or("This version has no client to download")?;
    let jar = paths::join(&paths::root().join("versions"), &format!("{id}.jar"))?;
    files.push(Download { url: client.url.clone(), path: jar.clone(), sha1: client.sha1.clone(), size: client.size });
    classpath.push(jar.clone());

    let mut jvm_args = if version.arguments.jvm.is_empty() {
        let first = cfg!(target_os = "macos").then_some("-XstartOnFirstThread");
        first.into_iter().chain(["-Djava.library.path=${natives_directory}", "-cp", "${classpath}"]).map(String::from).collect()
    } else {
        flatten(&version.arguments.jvm)
    };
    if version.arguments.jvm.is_empty() && java_version.major_version == 8 && cfg!(target_os = "macos") {
        // LWJGL 2 runs its own window thread and hangs with this flag.
        if libs.iter().any(|l| l.name.starts_with("org.lwjgl.lwjgl:")) {
            jvm_args.remove(0);
        }
    }
    if let Some(l) = version.logging.get("client") {
        let path = paths::join(&paths::assets().join("log_configs"), l.file.id.as_deref().unwrap_or("client.xml"))?;
        jvm_args.push(l.argument.replace("${path}", &path.to_string_lossy()));
        files.push(Download { url: l.file.url.clone(), path, sha1: l.file.sha1.clone(), size: l.file.size });
    }
    let mut game_args = match &version.minecraft_arguments {
        Some(s) => s.split_whitespace().map(String::from).collect(),
        None => flatten(&version.arguments.game),
    };
    let mut main_class = version.main_class.clone();
    if let Some(f) = &profile {
        main_class = f.main_class.clone();
        jvm_args.extend(flatten(&f.arguments.jvm));
        game_args.extend(flatten(&f.arguments.game));
    }

    let index: AssetIndex = net::cached_json(
        &version.asset_index.url,
        &paths::join(&paths::assets().join("indexes"), &format!("{}.json", version.assets))?,
        version.asset_index.sha1.as_deref(),
    )?;
    for o in index.objects.values() {
        let rel = format!("{}/{}", o.hash.get(..2).ok_or("Bad asset hash")?, o.hash);
        files.push(Download {
            url: format!("https://resources.download.minecraft.net/{rel}"),
            path: paths::join(&paths::assets().join("objects"), &rel)?,
            sha1: Some(o.hash.clone()),
            size: Some(o.size),
        });
    }

    for (rel, f) in &java_files.files {
        if let JavaFile::File { downloads, .. } = f {
            let raw = downloads.get("raw").ok_or("Java download is missing a file")?;
            files.push(Download { url: raw.url.clone(), path: paths::join(&java_dir, rel)?, sha1: raw.sha1.clone(), size: raw.size });
        }
    }

    net::fetch_all(files, p)?;

    let java = finish_java(&java_dir, &java_files, java_version.major_version)?;
    let patched = neoforge.map_or(Ok(vec![]), |n| n.run(&java, &jar, id, p))?;
    let natives = paths::root().join("natives").join(key(inst));
    std::fs::create_dir_all(&natives).context("Couldn't create the natives folder")?;
    for jar in &native_jars {
        unpack_natives(jar, &natives)?;
    }
    let assets_root = link_legacy_assets(&index)?;

    let classpath = classpath.into_iter()
        .map(|p| { let n = std::fs::metadata(&p).context(p.display())?.len(); Ok((p, n)) })
        .collect::<Result<Vec<_>>>()?;
    let recipe = Recipe {
        java, main_class, classpath, patched, jvm_args, game_args,
        assets_root, asset_index: version.assets, natives, kind: version.kind,
    };
    // Written last: its presence means the install finished.
    paths::write(&recipe_path(inst), &serde_json::to_vec(&recipe).unwrap())?;
    Ok(recipe)
}

/// Which of Mojang's builds this computer runs.
struct System { java: &'static str, arch: &'static str }
impl System {
    #[cfg(target_os = "macos")]
    fn pick(libs: &[Library], has_java: impl Fn(&str) -> bool, id: &str) -> Result<Self> {
        // Before 1.19 Mojang shipped Intel-only natives, so Java has to be Intel as well.
        let has_arm = libs.iter().any(|l| l.name.ends_with("macos-arm64"));
        let arm = cfg!(target_arch = "aarch64") && has_arm && has_java("mac-os-arm64");
        if cfg!(target_arch = "aarch64") && !arm && !Path::new("/Library/Apple/usr/libexec/oah/libRosettaRuntime").exists() {
            return Err(format!("Minecraft {id} needs Rosetta. Install it with: softwareupdate --install-rosetta"));
        }
        Ok(if arm { Self { java: "mac-os-arm64", arch: "arm64" } } else { Self { java: "mac-os", arch: "x64" } })
    }
    #[cfg(target_os = "macos")]
    fn wants(&self, lib: &str, all: &HashSet<String>) -> bool {
        if self.arch == "arm64" {
            !(lib.ends_with(":natives-macos") && all.contains(&format!("{lib}-arm64")))
        } else {
            !lib.ends_with("macos-arm64")
        }
    }
    /// Windows on ARM runs these too, through its own emulation.
    #[cfg(windows)]
    fn pick(_: &[Library], _: impl Fn(&str) -> bool, _: &str) -> Result<Self> { Ok(Self { java: "windows-x64", arch: "x64" }) }
    #[cfg(windows)]
    fn wants(&self, lib: &str, _: &HashSet<String>) -> bool { !lib.ends_with("windows-arm64") && !lib.ends_with("windows-x86") }
    /// Mojang only makes Linux builds for 64-bit Intel and AMD.
    #[cfg(target_os = "linux")]
    fn pick(_: &[Library], _: impl Fn(&str) -> bool, id: &str) -> Result<Self> {
        if !cfg!(target_arch = "x86_64") { return Err(format!("Mojang doesn't make Minecraft {id} for this processor")); }
        Ok(Self { java: "linux", arch: "x64" })
    }
    #[cfg(target_os = "linux")]
    fn wants(&self, lib: &str, _: &HashSet<String>) -> bool { !lib.ends_with("aarch_64") && !lib.ends_with("arm64") }
}

fn fabric_profile(id: &str) -> Result<Profile> {
    #[derive(Deserialize)]
    struct Row { loader: Loader }
    #[derive(Deserialize)]
    struct Loader { version: String, stable: bool }
    let rows: Vec<Row> = net::get_json(&format!("{FABRIC}/loader/{id}"))?;
    let l = rows.iter().find(|r| r.loader.stable).or(rows.first())
        .ok_or_else(|| format!("Fabric doesn't support Minecraft {id} yet"))?;
    net::get_json(&format!("{FABRIC}/loader/{id}/{}/profile/json", l.loader.version))
}

fn download(a: &Artifact, base: &Path) -> Result<Download> {
    let rel = a.path.as_deref().ok_or("A library has no path")?;
    Ok(Download { url: a.url.clone(), path: paths::join(base, rel)?, sha1: a.sha1.clone(), size: a.size })
}

fn library_file(l: &Library) -> Result<Option<Download>> {
    if let Some(d) = &l.downloads {
        return d.artifact.as_ref().map(|a| download(a, &paths::libraries())).transpose();
    }
    let rel = maven_path(&l.name).ok_or_else(|| format!("Odd library name: {}", l.name))?;
    let base = l.url.as_deref().unwrap_or("https://libraries.minecraft.net/");
    Ok(Some(Download {
        url: format!("{}/{rel}", base.trim_end_matches('/')),
        path: paths::join(&paths::libraries(), &rel)?,
        sha1: l.sha1.clone(),
        size: l.size,
    }))
}

fn has_java(dir: &Path, files: &JavaFiles) -> bool {
    files.files.keys().any(|rel| rel.ends_with(system::JAVA) && paths::join(dir, rel).is_ok_and(|p| p.exists()))
}

fn finish_java(dir: &Path, files: &JavaFiles, major: u32) -> Result<PathBuf> {
    let mut java = None;
    for (rel, f) in &files.files {
        let path = paths::join(dir, rel)?;
        match f {
            JavaFile::File { executable: true, .. } => {
                system::make_executable(&path).context("Couldn't set up Java")?;
                if rel.ends_with(system::JAVA) { java = Some(path); }
            }
            JavaFile::Link { target } if path.symlink_metadata().is_err() => {
                if let Some(d) = path.parent() { std::fs::create_dir_all(d).context("Couldn't set up Java")?; }
                system::link(target, &path).context("Couldn't set up Java")?;
            }
            _ => {}
        }
    }
    let java = java.ok_or("The Java download has no java program in it")?;
    // Mojang leaves out the JDK's own class archive. Building it takes a second or two, once,
    // and every later start of Java is quicker. Failing only costs speed.
    //
    // Archiving Minecraft's classes the same way (-XX:+AutoCreateSharedArchive) was tried and
    // dropped: few of them get stored, so it saved nothing and made the first start much slower.
    let archive = java.with_file_name(if cfg!(windows) { "server/classes.jsa" } else { "../lib/server/classes.jsa" });
    if major >= 19 && !archive.exists() {
        let _ = system::command(&java).arg("-Xshare:dump")
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    }
    Ok(java)
}

fn unpack_natives(jar: &Path, dir: &Path) -> Result<()> {
    let file = std::fs::File::open(jar).context(jar.display())?;
    let mut zip = zip::ZipArchive::new(file).context(jar.display())?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).context(jar.display())?;
        let name = f.name().context(jar.display())?.rsplit('/').next().unwrap_or("").to_string();
        if [".dylib", ".jnilib", ".so", ".dll"].iter().any(|e| name.ends_with(e)) {
            let mut out = std::fs::File::create(dir.join(name)).context("Couldn't unpack natives")?;
            std::io::copy(&mut f, &mut out).context("Couldn't unpack natives")?;
        }
    }
    Ok(())
}

/// Versions before 1.7.10 look assets up by file name instead of by hash.
fn link_legacy_assets(index: &AssetIndex) -> Result<PathBuf> {
    let target = if index.map_to_resources { paths::assets().join("resources") }
        else if index.is_virtual { paths::assets().join("virtual/legacy") }
        else { return Ok(paths::assets()) };
    for (name, o) in &index.objects {
        let to = paths::join(&target, name)?;
        if !to.exists() {
            if let Some(d) = to.parent() { std::fs::create_dir_all(d).context("Couldn't create assets")?; }
            std::fs::copy(paths::assets().join("objects").join(&o.hash[..2]).join(&o.hash), &to).context("Couldn't copy assets")?;
        }
    }
    Ok(target)
}
