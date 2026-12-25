use super::{Result, paths, supporter::Looks};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Offline, Microsoft, Ely }
impl Kind {
    pub fn name(self) -> &'static str { match self { Self::Offline => "Offline", Self::Microsoft => "Microsoft", Self::Ely => "Ely.by" } }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Account {
    pub kind: Kind,
    pub name: String,
    pub uuid: String,
}

impl Account {
    /// Same UUID a vanilla server in offline mode would hand out for this name.
    pub fn offline(name: &str) -> Result<Self> {
        let name = name.trim();
        if !(3..=16).contains(&name.len()) || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err("Use 3 to 16 letters, numbers or underscores".into());
        }
        let mut h: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}")).into();
        h[6] = h[6] & 0x0f | 0x30;
        h[8] = h[8] & 0x3f | 0x80;
        Ok(Self { kind: Kind::Offline, name: name.into(), uuid: super::net::hex(&h) })
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Loader { None, Fabric, NeoForge }
impl Loader {
    pub const ALL: [Self; 3] = [Self::None, Self::Fabric, Self::NeoForge];
    pub fn name(self) -> &'static str {
        match self { Self::None => "None", Self::Fabric => "Fabric", Self::NeoForge => "NeoForge" }
    }
    /// The name used by Modrinth and in Glint's own files.
    pub fn id(self) -> &'static str {
        match self { Self::None => "vanilla", Self::Fabric => "fabric", Self::NeoForge => "neoforge" }
    }
    fn from_fabric(on: bool) -> Self { if on { Self::Fabric } else { Self::None } }
}

/// A named copy of the game with its own worlds, mods and options.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(from = "SavedInstance")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub version: String,
    pub loader: Loader,
    /// The exact loader build a modpack asks for. Without it the newest one is installed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loader_version: Option<String>,
}
/// Before NeoForge was added, the loader was saved as `fabric: true` or `false`.
#[derive(Deserialize)]
struct SavedInstance { id: String, name: String, version: String, loader: Option<Loader>, #[serde(default)] fabric: bool, loader_version: Option<String> }
impl From<SavedInstance> for Instance {
    fn from(s: SavedInstance) -> Self {
        Self { id: s.id, name: s.name, version: s.version, loader: s.loader.unwrap_or(Loader::from_fabric(s.fabric)), loader_version: s.loader_version }
    }
}
/// The instance made from the single profile that existed before instances did.
const FIRST: &str = "default";

impl Instance {
    pub fn new(name: &str, version: &str, loader: Loader) -> Self {
        let name = if name.trim().is_empty() { version } else { name.trim() };
        let slug: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).take(40).collect();
        let slug = match slug.trim_matches('-') { "" | FIRST => "instance", s => s }.to_string();
        let taken = |id: &str| paths::instances().join(id).exists();
        let id = (1..).map(|n| if n == 1 { slug.clone() } else { format!("{slug}-{n}") }).find(|id| !taken(id)).unwrap();
        Self { id, name: name.into(), version: version.into(), loader, loader_version: None }
    }
    pub fn first(version: &str, loader: Loader) -> Self {
        Self { id: FIRST.into(), name: version.into(), version: version.into(), loader, loader_version: None }
    }
    pub fn dir(&self) -> std::path::PathBuf {
        if self.id == FIRST { paths::game() } else { paths::instances().join(&self.id) }
    }
    pub fn mods(&self) -> std::path::PathBuf {
        if self.id == FIRST { paths::game().join("mods").join(&self.version) } else { self.dir().join("mods") }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub instances: Vec<Instance>,
    pub current: usize,
    /// Only read, to turn an older config into its first instance.
    #[serde(skip_serializing)]
    version: Option<String>,
    #[serde(skip_serializing)]
    fabric: bool,
    pub memory_mb: u32,
    pub hide_while_playing: bool,
    /// Install the Java a version needs without asking first.
    pub auto_java: bool,
    /// Less flashing and motion, here and in Minecraft.
    pub calm: bool,
    pub contrast: bool,
    /// The code from a donation, checked again on every start.
    pub supporter: String,
    pub looks: Looks,
    pub client_id: String,
    pub accounts: Vec<Account>,
    pub active: usize,
}

#[cfg(target_os = "linux")]
pub fn system_memory_mb() -> u32 {
    let info = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let kb = info.lines().find_map(|l| l.strip_prefix("MemTotal:")?.trim().strip_suffix("kB")?.trim().parse::<u64>().ok());
    kb.map_or(4096, |kb| (kb >> 10) as u32)
}
#[cfg(windows)]
pub fn system_memory_mb() -> u32 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 { return 4096; }
    (m.ullTotalPhys >> 20) as u32
}
#[cfg(target_os = "macos")]
pub fn system_memory_mb() -> u32 {
    (objc2_foundation::NSProcessInfo::processInfo().physicalMemory() >> 20) as u32
}

/// The end of the memory slider: everything the computer has, up to 32 GB.
pub fn max_memory_mb() -> u32 { whole_gb(system_memory_mb()) }
/// Systems keep a little for themselves, so a 16 GB computer reports 15.6 or so.
fn whole_gb(mb: u32) -> u32 { ((mb + 512) / 1024).clamp(2, 32) * 1024 }

impl Default for Config {
    fn default() -> Self {
        Self {
            instances: vec![],
            current: 0,
            version: None,
            fabric: true,
            memory_mb: (system_memory_mb() / 4).clamp(2048, 4096),
            hide_while_playing: true,
            auto_java: false,
            calm: false,
            contrast: false,
            supporter: String::new(),
            looks: Looks::default(),
            client_id: String::new(),
            accounts: vec![],
            active: 0,
        }
    }
}

impl Config {
    fn path() -> std::path::PathBuf { paths::home().join("config.json") }
    pub fn load() -> Self {
        super::folder::recover();
        let Ok(bytes) = std::fs::read(Self::path()) else { return Self::default() };
        serde_json::from_slice::<Self>(&bytes).map(Self::upgrade).unwrap_or_else(|_| {
            // Keep the unreadable file so nobody loses their account list to a typo.
            let _ = std::fs::rename(Self::path(), Self::path().with_extension("broken.json"));
            Self::default()
        })
    }
    fn upgrade(mut self) -> Self {
        self.memory_mb = self.memory_mb.clamp(1024, max_memory_mb());
        if let (true, Some(v)) = (self.instances.is_empty(), self.version.take()) {
            self.instances.push(Instance::first(&v, Loader::from_fabric(self.fabric)));
        }
        self
    }
    /// The selected instance, or one with the newest release before any was made.
    pub fn instance(&self, latest: Option<&str>) -> Option<Instance> {
        self.instances.get(self.current).or(self.instances.first()).cloned()
            .or_else(|| latest.map(|v| Instance::first(v, Loader::from_fabric(self.fabric))))
    }
    pub fn add_instance(&mut self, i: Instance) {
        self.instances.push(i);
        self.current = self.instances.len() - 1;
    }
    pub fn remove_instance(&mut self, id: &str) {
        let Some(i) = self.instances.iter().position(|x| x.id == id) else { return };
        self.instances.remove(i);
        if self.current > i || self.current >= self.instances.len() { self.current = self.current.saturating_sub(1); }
    }
    pub fn save(&self) -> Result<()> {
        paths::write(&Self::path(), &serde_json::to_vec_pretty(self).unwrap())
    }
    pub fn account(&self) -> Option<&Account> { self.accounts.get(self.active) }
    pub fn add(&mut self, a: Account) {
        self.active = match self.accounts.iter().position(|b| b.uuid == a.uuid && b.kind == a.kind) {
            Some(i) => { self.accounts[i] = a; i }
            None => { self.accounts.push(a); self.accounts.len() - 1 }
        };
    }
    pub fn remove(&mut self, i: usize) -> Account {
        let a = self.accounts.remove(i);
        if self.active > i || self.active >= self.accounts.len() {
            self.active = self.active.saturating_sub(1);
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_uuid_matches_vanilla() {
        // Java: UUID.nameUUIDFromBytes("OfflinePlayer:Notch".getBytes(UTF_8))
        assert_eq!(Account::offline("Notch").unwrap().uuid, "b50ad385829d3141a2167e7d7539ba7f");
        assert!(Account::offline("no").is_err() && Account::offline("bad name").is_err());
    }
    #[test]
    fn an_older_config_becomes_the_first_instance_in_the_same_folder() {
        let c: Config = serde_json::from_str(r#"{"version":"26.4.1","fabric":true,"memory_mb":1024,"snapshots":false}"#).unwrap();
        let c = c.upgrade();
        let i = c.instance(Some("99")).unwrap();
        assert_eq!((i.name.as_str(), i.loader, c.memory_mb), ("26.4.1", Loader::Fabric, 1024));
        assert_eq!((i.dir(), i.mods()), (paths::game(), paths::game().join("mods/26.4.1")));
    }
    #[test]
    fn the_memory_slider_ends_at_what_the_computer_has() {
        assert_eq!([1_900, 7_800, 8_192, 15_900, 65_000].map(whole_gb), [2, 8, 8, 16, 32].map(|g| g * 1024));
    }
    #[test]
    fn loaders_survive_saving_and_older_files() {
        let old = |f| serde_json::from_str::<Instance>(&format!(r#"{{"id":"a","name":"A","version":"1.21.1","fabric":{f}}}"#)).unwrap().loader;
        assert_eq!((old(true), old(false)), (Loader::Fabric, Loader::None));
        let i = Instance { loader_version: Some("21.1.1".into()), ..Instance::new("A", "1.21.1", Loader::NeoForge) };
        assert_eq!(serde_json::from_str::<Instance>(&serde_json::to_string(&i).unwrap()).unwrap(), i);
    }
    #[test]
    fn instance_folders_stay_inside_the_data_folder() {
        let i = Instance::new("../../My Pack!", "1.21.11", Loader::Fabric);
        assert!(i.dir().starts_with(paths::instances()) && !i.id.contains(['.', '/']));
        assert_eq!(Instance::new("  ", "1.21.11", Loader::None).name, "1.21.11");
    }
    #[test]
    fn removing_keeps_the_selection() {
        let mut c = Config::default();
        for n in ["aaa", "bbb", "ccc"] { c.add(Account::offline(n).unwrap()); }
        c.remove(0);
        assert_eq!(c.account().unwrap().name, "ccc");
        c.remove(1);
        assert_eq!(c.account().unwrap().name, "bbb");
        c.remove(0);
        assert!(c.account().is_none());
    }
}
