//! Work that must not block the window. The interface polls `Shared` once per frame.
use crate::core::{Result, auth::{self, DeviceCode}, boost, ely, folder, config::{Account, Config, Instance, Kind}, install, launch, meta::Catalog, mods::{self, Hit, Manual}, packs, net::{CANCELLED, Progress}, paths};
use std::{collections::HashMap, io::{Read, Seek, SeekFrom}, sync::{Arc, Mutex, atomic::Ordering::Relaxed}, thread, time::Duration};

/// What the heart button says until there is a page to open.
pub const DONATE: (&str, &str) = ("Coming soon", "There's no way to donate yet. Thank you for wanting to!");

#[derive(Clone, PartialEq, Debug, Default)]
pub enum Status { #[default] Idle, Preparing, Installing, Starting, Playing, Moving, Failed(String) }
impl Status {
    pub fn busy(&self) -> bool { !matches!(self, Self::Idle | Self::Failed(_)) }
}

#[derive(Clone, Default)]
pub enum Login { #[default] None, Requesting, Waiting(DeviceCode),
    /// Ely.by wants the code from the person's authenticator app.
    NeedsCode, Failed(String), Done(Account) }

impl Login { pub fn is_requesting(&self) -> bool { matches!(self, Self::Requesting) } }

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
    /// The instances speed mods are being added to.
    pub boosting: Vec<String>,
    /// Titles and messages still to be shown, one per finished instance.
    pub boosted: Vec<(String, String)>,
}

/// A modpack being turned into an instance.
#[derive(Clone, Default)]
pub enum Pack { #[default] None, Working(String, Arc<Progress>), Failed(String), Done(Instance) }

/// A Java that has to be installed before `version` can run.
#[derive(Clone)]
pub struct JavaAsk { pub version: String, pub major: u32, pub mb: u64 }

#[derive(Default)]
pub struct State {
    /// A folder someone picked for the game files, waiting for their answer.
    pub folder_ask: Option<folder::Plan>,
    pub java_ask: Option<JavaAsk>,
    pub java_answer: Option<bool>,
    pub pack: Pack,
    pub mods: Mods,
    pub status: Status,
    pub login: Login,
    pub login_attempt: u64,
    /// The page of the browser sign-in that is already being waited for.
    login_page: Option<String>,
    /// Goes up when an account's skin changes, so the player is drawn again.
    pub skin_changes: u64,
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

/// Looks at a folder picked for the game files; None is the usual one. The question about it follows.
pub fn plan_folder(s: &Shared, picked: Option<std::path::PathBuf>) {
    let s = s.clone();
    thread::spawn(move || match folder::plan(picked.as_deref()) {
        Ok(p) => update(&s, |s| s.folder_ask = Some(p)),
        Err(e) => update(&s, |s| s.mods.boosted.push(("Couldn't use that folder".into(), e))),
    });
}
/// Moves the game files, or with `stay` only starts using the other folder.
pub fn change_folder(s: &Shared, plan: folder::Plan, stay: bool) {
    {
        let mut s = s.lock().unwrap();
        s.folder_ask = None;
        s.revision += 1;
        if s.status.busy() || !s.mods.boosting.is_empty() || matches!(s.pack, Pack::Working(..)) {
            s.mods.boosted.push(("Glint is busy".into(), "Close Minecraft, or wait until the download is done, and try again.".into()));
            return;
        }
        s.status = Status::Moving;
        s.progress = Arc::new(Progress::default());
        s.progress.total.store(plan.bytes, Relaxed);
    }
    let s = s.clone();
    thread::spawn(move || {
        let p = s.lock().unwrap().progress.clone();
        let done = if stay { folder::switch(&plan.to).map(|_| None) } else { folder::relocate(&plan.to, &p) };
        let place = plan.to.display();
        let say = match done {
            Ok(Some(warning)) => Some(("Files moved", warning)),
            Ok(None) if stay => Some(("Folder changed", format!("Glint now uses {place}."))),
            Ok(None) => Some(("Files moved", format!("They are in {place} now."))),
            Err(e) if e == CANCELLED => Some(("Stopped", "Everything is still in the old folder.".into())),
            Err(e) => Some(("Couldn't move the files", e)),
        };
        update(&s, |s| { s.status = Status::Idle; if let Some((t, m)) = say { s.mods.boosted.push((t.into(), m)); } });
        load_catalog(&s);
    });
}
/// Says at the start when the drive with the game files isn't connected.
pub fn check_folder(s: &Shared) {
    if let Some(m) = paths::missing() { update(s, |s| s.mods.boosted.push(("Game files not found".into(), m))); }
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
    if let Some(m) = paths::missing() { return Err(m); }
    let version = inst.version.as_str();
    let set = |st: Status| update(s, |s| s.status = st);
    let (token, agent) = match account.kind {
        Kind::Microsoft => (Some(auth::session(auth::client_id(&cfg.client_id).as_deref(), account)?.access), None),
        Kind::Ely => { let (t, a) = ely::session(account)?; (Some(t), a) }
        Kind::Offline => (None, None),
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
    let mut child = launch::start(&recipe, cfg, account, token.as_deref(), agent.as_deref(), inst)?;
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
    update(s, |s| { s.login = Login::Requesting; s.login_page = None; s.login_attempt += 1; attempt = s.login_attempt; });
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
/// Starts the browser sign-in next to the code, and gives the page to open. Whichever ends first counts.
pub fn browser_sign_in(s: &Shared, client: &str) -> Option<String> {
    let attempt = {
        let s = s.lock().unwrap();
        if s.login_page.is_some() { return s.login_page.clone(); }
        s.login_attempt
    };
    let b = match auth::Browser::new(client) { Ok(b) => b, Err(e) => { update(s, |s| s.login = Login::Failed(e)); return None; } };
    let page = b.url.clone();
    update(s, |s| s.login_page = Some(page.clone()));
    let s = s.clone();
    thread::spawn(move || {
        let stale = || s.lock().unwrap().login_attempt != attempt;
        let result = b.finish(stale);
        if !stale() {
            // The code stops counting too, so the person sees one result.
            update(&s, |s| { s.login_attempt += 1; s.login_page = None; s.login = match result { Ok(a) => Login::Done(a), Err(e) => Login::Failed(e) }; });
        }
    });
    Some(page)
}
pub fn waiting_for_browser(s: &Shared) -> bool { s.lock().unwrap().login_page.is_some() }
pub fn ely_sign_in(s: &Shared, name: String, password: String, code: String) {
    let mut attempt = 0;
    update(s, |s| { s.login = Login::Requesting; s.login_attempt += 1; attempt = s.login_attempt; });
    let s = s.clone();
    thread::spawn(move || {
        let result = ely::sign_in(&name, &password, &code);
        if s.lock().unwrap().login_attempt == attempt {
            update(&s, |s| s.login = match result { Ok(a) => Login::Done(a), Err(ely::Failed::NeedsCode) => Login::NeedsCode, Err(ely::Failed::Other(e)) => Login::Failed(e) });
        }
    });
}
pub fn cancel_sign_in(s: &Shared) {
    update(s, |s| { s.login = Login::None; s.login_page = None; s.login_attempt += 1; });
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

pub fn is_boosting(s: &Shared, i: &Instance) -> bool { s.lock().unwrap().mods.boosting.contains(&i.id) }
/// The next message about speed mods. Call it only when nothing else is asking the person something.
pub fn next_boosted(s: &Shared) -> Option<(String, String)> {
    let mut s = s.lock().unwrap();
    if s.java_ask.is_some() || s.folder_ask.is_some() || s.mods.boosted.is_empty() { None } else { Some(s.mods.boosted.remove(0)) }
}
/// Adds the ticked speed mods. Ask first: this downloads files.
/// Sends a skin to Minecraft and reports back in a message. The account's name is in it, as people can have several.
pub fn change_skin(s: &Shared, client: Option<String>, account: Account, png: Vec<u8>, slim: bool) {
    let s = s.clone();
    thread::spawn(move || {
        let done = match auth::upload_skin(client.as_deref(), &account, &png, slim) {
            Ok(()) => ("Skin changed".to_string(), format!("{} wears it in Minecraft now. A game that's already running needs a restart.", account.name)),
            Err(e) => ("Couldn't change the skin".into(), e),
        };
        update(&s, |s| { s.mods.boosted.push(done); s.skin_changes += 1; });
    });
}
/// The question before a skin goes to Minecraft.
pub fn skin_question(a: &Account, slim: bool) -> String {
    format!("{} will wear it in Minecraft, with {} arms. Other players will see it, and it replaces the skin you have now.", a.name, if slim { "slim" } else { "wide" })
}
pub fn boost(s: &Shared, inst: Instance, picks: boost::Picks) {
    if !boost::any(picks) || is_boosting(s, &inst) { return; }
    update(s, |s| s.mods.boosting.push(inst.id.clone()));
    let s = s.clone();
    thread::spawn(move || {
        let done = boost::turn_on(&inst, picks);
        update(&s, |s| { s.mods.boosting.retain(|id| *id != inst.id); s.mods.boosted.push(done); });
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::config::Loader;
    /// Needs the internet: GLINT_HOME=/some/empty/folder cargo test two_at_once -- --ignored
    #[test]
    #[ignore]
    fn two_at_once() {
        let s = Shared::default();
        let (a, b) = (Instance::new("one", "26.4.1", Loader::Fabric), Instance::new("two", "1.21.1", Loader::NeoForge));
        boost(&s, a.clone(), [true, false, false, false, true]);
        boost(&s, b.clone(), [false, true, false, false, false]);
        boost(&s, b.clone(), boost::ALL); // Already busy, so this one is ignored.
        assert!(is_boosting(&s, &a) && is_boosting(&s, &b));
        while !s.lock().unwrap().mods.boosting.is_empty() { thread::sleep(Duration::from_millis(100)); }
        let count = |i: &Instance| mods::local(i).iter().filter(|m| m.enabled).map(|m| m.title.clone()).collect::<Vec<_>>();
        println!("{:?} {:?}", count(&a), count(&b));
        assert!(count(&a).len() >= 2 && count(&b).len() == 1);
        assert!(next_boosted(&s).is_some() && next_boosted(&s).is_some() && next_boosted(&s).is_none());
        // Another choice: Sodium goes off, ImmediatelyFast stays, Lithium is new.
        boost::turn_off(&a).unwrap();
        assert!(!boost::is_on(&a));
        assert_eq!(boost::picks(&a), [true, false, false, false, true]);
        boost::turn_on(&a, [false, true, false, false, true]);
        let now = count(&a);
        println!("{now:?}");
        assert!(now.iter().any(|t| t == "Lithium") && now.iter().any(|t| t == "ImmediatelyFast") && !now.iter().any(|t| t == "Sodium"));
        // Someone's own copy of a mod is left alone when it isn't ticked.
        let own = mods::local(&b)[0].file.clone();
        let c = Instance::new("three", "1.21.1", Loader::NeoForge);
        std::fs::create_dir_all(c.mods()).unwrap();
        std::fs::copy(&own, c.mods().join("mine.jar")).unwrap();
        boost::turn_on(&c, [false, false, true, false, false]);
        assert!(c.mods().join("mine.jar").exists() && count(&c).len() == 2);
        boost::turn_on(&c, [false, true, true, false, false]);
        boost::turn_off(&c).unwrap();
        assert!(c.mods().join("mine.jar").exists() && count(&c).len() == 1);
    }
}
