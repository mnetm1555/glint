//! Work that must not block the window. The interface polls `Shared` once per frame.
use crate::core::{Result, auth::{self, DeviceCode}, boost, config::{Account, Config, Instance, Kind}, install, launch, meta::Catalog, mods::{self, Hit, Manual}, packs, net::{CANCELLED, Progress}, paths};
use std::{collections::HashMap, io::{Read, Seek, SeekFrom}, sync::{Arc, Mutex, atomic::Ordering::Relaxed}, thread, time::Duration};

#[derive(Clone, PartialEq, Debug, Default)]
pub enum Status { #[default] Idle, Preparing, Installing, Starting, Playing, Failed(String) }
impl Status {
    pub fn busy(&self) -> bool { !matches!(self, Self::Idle | Self::Failed(_)) }
}

#[derive(Clone, Default)]
pub enum Login { #[default] None, Requesting, Waiting(DeviceCode), Failed(String), Done(Account) }

#[derive(Clone, PartialEq, Debug)]
pub enum ModStatus { Working, Done, Manual(Vec<Manual>) }

#[derive(Clone, Default)]
pub enum Results { #[default] Loading, Ready(Vec<Hit>), Failed(String) }

#[derive(Default)]
pub struct Mods {
    pub results: Results,
    /// Keyed by instance and mod.
    pub status: HashMap<(String, String), ModStatus>,
    search: u64,
    /// The instance Boost FPS is adding mods to.
    pub boosting: Option<String>,
    /// Title and message to show once it is done.
    pub boosted: Option<(String, String)>,
}

/// A modpack being turned into an instance.
#[derive(Clone, Default)]
pub enum Pack { #[default] None, Working(String, Arc<Progress>), Failed(String), Done(Instance) }

/// A Java that has to be installed before `version` can run.
#[derive(Clone)]
pub struct JavaAsk { pub version: String, pub major: u32, pub mb: u64 }

#[derive(Default)]
pub struct State {
    pub java_ask: Option<JavaAsk>,
    pub java_answer: Option<bool>,
    pub pack: Pack,
    pub mods: Mods,
    pub status: Status,
    pub login: Login,
    pub login_attempt: u64,
    pub catalog: Option<Catalog>,
    pub catalog_error: Option<String>,
    pub progress: Arc<Progress>,
    /// Goes up on every change, so the interface knows when to look.
    pub revision: u64,
}
pub type Shared = Arc<Mutex<State>>;

pub fn update(s: &Shared, f: impl FnOnce(&mut State)) {
    let mut s = s.lock().unwrap();
    f(&mut s);
    s.revision += 1;
}

pub fn load_catalog(s: &Shared) {
    let s = s.clone();
    thread::spawn(move || {
        if let Some(c) = Catalog::cached() { update(&s, |s| s.catalog = Some(c)); }
        match Catalog::fetch() {
            Ok(c) => update(&s, |s| { s.catalog = Some(c); s.catalog_error = None; }),
            Err(e) => update(&s, |s| s.catalog_error = Some(e)),
        }
    });
}

/// Reads the game's files once so macOS has them in memory by the time Play is pressed.
pub fn warm_up(i: Instance) {
    thread::spawn(move || {
        let Some(r) = install::ready(&i) else { return };
        let mut buf = vec![0; 1 << 20];
        for p in r.classpath.iter().chain(&r.patched).map(|(p, _)| p) {
            if let Ok(mut f) = std::fs::File::open(p) {
                while f.read(&mut buf).is_ok_and(|n| n > 0) {}
            }
        }
    });
}

pub fn play(s: &Shared, cfg: Config, account: Account, inst: Instance) {
    let progress = Arc::new(Progress::default());
    update(s, |s| { s.status = Status::Preparing; s.progress = progress.clone(); });
    let s = s.clone();
    thread::spawn(move || {
        let end = match run(&s, &cfg, &account, &inst, &progress) {
            Err(e) if e != CANCELLED => Status::Failed(e),
            _ => Status::Idle,
        };
        update(&s, |s| s.status = end);
    });
}

fn run(s: &Shared, cfg: &Config, account: &Account, inst: &Instance, p: &Arc<Progress>) -> Result<()> {
    let version = inst.version.as_str();
    let set = |st: Status| update(s, |s| s.status = st);
    let session = match account.kind {
        Kind::Microsoft => Some(auth::session(auth::client_id(&cfg.client_id).as_deref(), account)?),
        Kind::Offline => None,
    };
    let recipe = match install::ready(inst) {
        Some(r) => r,
        None => {
            set(Status::Installing);
            let catalog = s.lock().unwrap().catalog.clone();
            let catalog = catalog.map_or_else(Catalog::fetch, Ok)?;
            let entry = catalog.manifest.versions.iter().find(|e| e.id == version)
                .ok_or_else(|| format!("Minecraft {version} isn't in Mojang's list"))?;
            install::install(entry, inst, p, &|major, mb| cfg.auto_java || ask_for_java(s, version, major, mb, p))?
        }
    };
    p.check()?;
    set(Status::Starting);
    let mut child = launch::start(&recipe, cfg, account, session.as_ref().map(|s| s.access.as_str()), inst)?;
    let (mut log, mut seen, mut ticks, mut playing) = (String::new(), 0u64, 0, false);
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            // 143 and 130 are how Java reports being asked to quit.
            return match status.code() {
                Some(0 | 130 | 143) => Ok(()),
                Some(c) => Err(format!("Minecraft closed unexpectedly (code {c})")),
                None => Err(format!("Minecraft was stopped by signal {}", crate::core::system::signal(status))),
            };
        }
        if !playing {
            if let Ok(mut f) = std::fs::File::open(paths::game_log()) {
                let mut new = Vec::new();
                if f.seek(SeekFrom::Start(seen)).is_ok() && f.read_to_end(&mut new).is_ok() {
                    seen += new.len() as u64;
                    log.push_str(&String::from_utf8_lossy(&new));
                }
            }
            ticks += 1;
            // Very old versions don't log a line we know, so give up waiting after a minute.
            if launch::log_says_ready(&log) || ticks > 600 {
                playing = true;
                log = String::new();
                set(Status::Playing);
            }
        }
        thread::sleep(Duration::from_millis(if playing { 500 } else { 100 }));
    }
}

/// Waits on the install thread until the window has an answer. Cancelling the install counts as no.
fn ask_for_java(s: &Shared, version: &str, major: u32, mb: u64, p: &Progress) -> bool {
    update(s, |s| { s.java_answer = None; s.java_ask = Some(JavaAsk { version: version.into(), major, mb }); });
    let yes = loop {
        if p.cancel.load(Relaxed) { break false; }
        if let Some(a) = s.lock().unwrap().java_answer { break a; }
        thread::sleep(Duration::from_millis(50));
    };
    update(s, |s| s.java_ask = None);
    yes
}

pub fn sign_in(s: &Shared, client: String) {
    let mut attempt = 0;
    update(s, |s| { s.login = Login::Requesting; s.login_attempt += 1; attempt = s.login_attempt; });
    let s = s.clone();
    thread::spawn(move || {
        let stale = || s.lock().unwrap().login_attempt != attempt;
        let result = auth::begin(&client).and_then(|code| {
            if stale() { return Err(CANCELLED.into()); }
            update(&s, |s| s.login = Login::Waiting(code.clone()));
            auth::finish(&client, &code, stale)
        });
        if !stale() {
            update(&s, |s| s.login = match result { Ok(a) => Login::Done(a), Err(e) => Login::Failed(e) });
        }
    });
}
pub fn cancel_sign_in(s: &Shared) {
    update(s, |s| { s.login = Login::None; s.login_attempt += 1; });
}
pub fn cancel_install(s: &Shared) {
    s.lock().unwrap().progress.cancel.store(true, Relaxed);
}

pub enum Find { Mods(Instance), Packs }
/// Searches after a short pause, so typing a word sends one request.
pub fn search_mods(s: &Shared, find: Find, text: String) {
    let mut turn = 0;
    update(s, |s| { s.mods.results = Results::Loading; s.mods.search += 1; turn = s.mods.search; });
    let s = s.clone();
    thread::spawn(move || {
        let stale = || s.lock().unwrap().mods.search != turn;
        if !text.is_empty() { thread::sleep(Duration::from_millis(300)); }
        if stale() { return; }
        let found = match &find { Find::Mods(i) => mods::search(text.trim(), i), Find::Packs => packs::search(text.trim()) };
        if stale() { return; }
        let icons: Vec<String> = found.iter().flatten().filter_map(|h| h.icon.clone()).filter(|u| !mods::icon_path(u).exists()).collect();
        update(&s, |s| s.mods.results = found.map_or_else(Results::Failed, Results::Ready));
        let _ = crate::core::net::parallel(&icons, 6, |_, url| {
            if stale() { return Err(CANCELLED.into()); }
            // A missing picture isn't worth an error; the row keeps its placeholder.
            if let Ok(b) = crate::core::net::get_bytes(url) && paths::write(&mods::icon_path(url), &b).is_ok() { update(&s, |_| {}); }
            Ok(())
        });
    });
}

pub fn install_mod(s: &Shared, hit: Hit, inst: Instance) {
    let key = (inst.id.clone(), hit.id.clone());
    update(s, |s| { s.mods.status.insert(key.clone(), ModStatus::Working); });
    let s = s.clone();
    thread::spawn(move || {
        let manual = mods::install(&hit, &inst);
        let end = if manual.is_empty() { ModStatus::Done } else { ModStatus::Manual(manual) };
        update(&s, |s| { s.mods.status.insert(key, end); });
    });
}

/// Adds the speed mods. Ask first: this downloads files.
pub fn boost(s: &Shared, inst: Instance) {
    if s.lock().unwrap().mods.boosting.is_some() { return; }
    update(s, |s| s.mods.boosting = Some(inst.id.clone()));
    let s = s.clone();
    thread::spawn(move || {
        let done = boost::turn_on(&inst);
        update(&s, |s| (s.mods.boosting, s.mods.boosted) = (None, Some(done)));
    });
}
pub enum PackFrom { Modrinth(Hit), File(std::path::PathBuf) }
pub fn install_pack(s: &Shared, from: PackFrom) {
    let title = match &from { PackFrom::Modrinth(h) => h.title.clone(), PackFrom::File(p) => p.file_stem().unwrap_or_default().to_string_lossy().into_owned() };
    let p = Arc::new(Progress::default());
    update(s, |s| s.pack = Pack::Working(title, p.clone()));
    let s = s.clone();
    thread::spawn(move || {
        let made = match &from { PackFrom::Modrinth(h) => packs::install(h, &p), PackFrom::File(f) => packs::install_file(f, &p) };
        update(&s, |s| s.pack = match made {
            Ok(i) => Pack::Done(i),
            Err(e) if e == CANCELLED => Pack::None,
            Err(e) => Pack::Failed(e),
        });
    });
}
