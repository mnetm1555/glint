use super::{Context, Result, paths};
use serde::de::DeserializeOwned;
use sha1::{Digest, Sha1};
use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed},
    },
    time::Duration,
};
use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig, TlsProvider},
};

const WORKERS: usize = 32;

pub fn agent() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        // The Mac uses its own encryption and certificates. Linux brings both along, because
        // OpenSSL's version differs between Fedora releases.
        let tls = TlsConfig::builder();
        let tls = if cfg!(target_os = "macos") {
            tls.provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier)
        } else {
            tls.provider(TlsProvider::Rustls).root_certs(RootCerts::WebPki)
        };
        Agent::config_builder()
            .tls_config(tls.build())
            .user_agent("Glint/0.1")
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .max_idle_connections(WORKERS * 2)
            .max_idle_connections_per_host(WORKERS)
            .build()
            .into()
    })
}

pub fn get_bytes(url: &str) -> Result<Vec<u8>> {
    let mut last = String::new();
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(400 * attempt));
        }
        match agent().get(url).call().and_then(|mut r| {
            r.body_mut().with_config().limit(64 << 20).read_to_vec()
        }) {
            Ok(b) => return Ok(b),
            Err(ureq::Error::StatusCode(c)) if c < 500 => {
                return Err(format!("{url} answered with status {c}"));
            }
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("Couldn't reach {}: {last}", host(url)))
}

pub fn get_json<T: DeserializeOwned>(url: &str) -> Result<T> {
    serde_json::from_slice(&get_bytes(url)?).context(format!("Unexpected answer from {}", host(url)))
}

fn host(url: &str) -> &str {
    url.split('/').nth(2).unwrap_or(url)
}

#[derive(Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
}
impl Progress {
    pub fn check(&self) -> Result<()> {
        if self.cancel.load(Relaxed) { Err(CANCELLED.into()) } else { Ok(()) }
    }
    pub fn fraction(&self) -> f64 {
        let t = self.total.load(Relaxed);
        if t == 0 { 0.0 } else { (self.done.load(Relaxed) as f64 / t as f64).min(1.0) }
    }
}
pub const CANCELLED: &str = "Cancelled";

#[derive(Clone, Debug)]
pub struct Download {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// True when the file on disk already matches the size and hash we were promised.
pub fn intact(d: &Download) -> bool {
    let Ok(meta) = std::fs::metadata(&d.path) else { return false };
    if d.size.is_some_and(|s| s != meta.len()) {
        return false;
    }
    let Some(want) = &d.sha1 else { return meta.len() > 0 };
    let Ok(mut f) = File::open(&d.path) else { return false };
    let (mut h, mut buf) = (Sha1::new(), vec![0; 1 << 16]);
    loop {
        match f.read(&mut buf) {
            Ok(0) => return hex(&h.finalize()) == *want,
            Ok(n) => h.update(&buf[..n]),
            Err(_) => return false,
        }
    }
}

fn fetch_once(d: &Download, tmp: &Path, p: &Progress) -> Result<()> {
    let mut res = agent().get(&d.url).call().context(&d.url)?;
    let mut body = res.body_mut().with_config().limit(1 << 30).reader();
    let mut out = File::create(tmp).context("Couldn't create a file")?;
    let (mut h, mut buf, mut got) = (Sha1::new(), vec![0; 1 << 16], 0u64);
    let result = (|| {
        loop {
            p.check()?;
            let n = body.read(&mut buf).context(&d.url)?;
            if n == 0 { break; }
            h.update(&buf[..n]);
            out.write_all(&buf[..n]).context("Couldn't save a download")?;
            got += n as u64;
            p.done.fetch_add(n as u64, Relaxed);
        }
        if d.size.is_some_and(|s| s != got) || d.sha1.as_ref().is_some_and(|s| *s != hex(&h.finalize())) {
            return Err(format!("{} arrived damaged", d.url));
        }
        std::fs::rename(tmp, &d.path).context("Couldn't save a download")
    })();
    if result.is_err() {
        p.done.fetch_sub(got, Relaxed);
        let _ = std::fs::remove_file(tmp);
    }
    result
}

/// Runs `f` over `items` on a pool of threads, stopping at the first error.
pub fn parallel<T: Sync>(items: &[T], workers: usize, f: impl Fn(usize, &T) -> Result<()> + Sync) -> Result<()> {
    let (next, failed) = (AtomicUsize::new(0), Mutex::new(None));
    std::thread::scope(|s| {
        for _ in 0..workers.min(items.len()) {
            s.spawn(|| {
                while failed.lock().unwrap().is_none() {
                    let i = next.fetch_add(1, Relaxed);
                    let Some(item) = items.get(i) else { break };
                    if let Err(e) = f(i, item) {
                        failed.lock().unwrap().get_or_insert(e);
                    }
                }
            });
        }
    });
    failed.into_inner().unwrap().map_or(Ok(()), Err)
}

/// Downloads whatever is missing or damaged. Intact files are left alone.
pub fn fetch_all(mut list: Vec<Download>, p: &Progress) -> Result<()> {
    list.sort_by(|a, b| a.path.cmp(&b.path));
    list.dedup_by(|a, b| a.path == b.path);
    let missing = Mutex::new(Vec::new());
    parallel(&list, 8, |_, d| {
        p.check()?;
        if !intact(d) {
            missing.lock().unwrap().push(d.clone());
        }
        Ok(())
    })?;
    let mut missing = missing.into_inner().unwrap();
    // Big files first, so the last seconds aren't spent waiting on one of them.
    missing.sort_by_key(|d| std::cmp::Reverse(d.size));
    for dir in missing.iter().filter_map(|d| d.path.parent()).collect::<std::collections::HashSet<_>>() {
        std::fs::create_dir_all(dir).context("Couldn't create a folder")?;
    }
    p.total.fetch_add(missing.iter().filter_map(|d| d.size).sum(), Relaxed);
    // Several calls can download into one folder at once, so the number is shared by all of them.
    static PART: AtomicU64 = AtomicU64::new(0);
    parallel(&missing, WORKERS, |_, d| {
        let tmp = d.path.with_file_name(format!(".part-{}-{}", PART.fetch_add(1, Relaxed), std::process::id()));
        let mut last = Ok(());
        for attempt in 0..4u64 {
            p.check()?;
            std::thread::sleep(Duration::from_millis(300 * attempt));
            last = fetch_once(d, &tmp, p);
            if last.is_ok() { break; }
        }
        last
    })
}

/// Small JSON files that never change once published.
pub fn cached_json<T: DeserializeOwned>(url: &str, path: &Path, sha1: Option<&str>) -> Result<T> {
    let d = Download { url: url.into(), path: path.into(), sha1: sha1.map(Into::into), size: None };
    if !intact(&d) {
        let bytes = get_bytes(url)?;
        if sha1.is_some_and(|s| s != hex(&Sha1::digest(&bytes))) {
            return Err(format!("{url} arrived damaged"));
        }
        paths::write(path, &bytes)?;
    }
    let bytes = std::fs::read(path).context(path.display())?;
    serde_json::from_slice(&bytes).context(format!("Couldn't read {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Packs and mods call `fetch_all` from several threads for files in one folder.
    #[test]
    fn downloads_running_together_keep_their_own_contents() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || for c in server.incoming() {
            std::thread::spawn(move || {
                let mut c = c.unwrap();
                let mut b = [0; 2048];
                let n = c.read(&mut b).unwrap_or(0);
                let id = String::from_utf8_lossy(&b[..n]).split_whitespace().nth(1).map(|p| p.as_bytes()[1]).unwrap_or(b'?');
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: 400000\r\nConnection: close\r\n\r\n");
                for _ in 0..8 { let _ = c.write_all(&[id; 50000]); std::thread::sleep(Duration::from_millis(3)); }
            });
        });
        let dir = std::env::temp_dir().join(format!("glint-net-{}", std::process::id()));
        let ids: Vec<u8> = (b'a'..=b'l').collect();
        let got = parallel(&ids, 12, |_, id| {
            let c = *id as char;
            let d = Download { url: format!("http://127.0.0.1:{port}/{c}"), path: dir.join(c.to_string()), sha1: Some(hex(&Sha1::digest(vec![*id; 400000]))), size: Some(400000) };
            fetch_all(vec![d.clone()], &Progress::default())?;
            if intact(&d) { Ok(()) } else { Err(format!("{c} is damaged")) }
        });
        let _ = std::fs::remove_dir_all(&dir);
        got.unwrap();
    }
}
