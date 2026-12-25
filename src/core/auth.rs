//! Microsoft sign-in with a device code: the password is only ever typed in the browser.
use super::{Context, Result, config::{Account, Kind}, net, secrets};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{io::{Read, Write}, net::{TcpListener, TcpStream}, time::{Duration, SystemTime, UNIX_EPOCH}};

const LOGIN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const SCOPE: &str = "XboxLive.signin offline_access";

/// Baked in with `GLINT_CLIENT_ID=… cargo build`, or typed into Settings.
pub fn client_id(setting: &str) -> Option<String> {
    let id = if setting.trim().is_empty() { option_env!("GLINT_CLIENT_ID").unwrap_or("") } else { setting.trim() };
    (!id.is_empty()).then(|| id.to_string())
}

/// Where people make a client ID, and where Mojang approves it.
pub const GET_ID: &str = "https://portal.azure.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade";
pub const APPROVE_ID: &str = "https://aka.ms/mce-reviewappid";
pub const NEED_ID: &str = "Microsoft sign-in needs a client ID. Get one from Microsoft, ask Mojang to approve it, then paste it here.";

/// Client IDs are GUIDs: 8, 4, 4, 4 and 12 hexadecimal digits with dashes between them.
pub fn looks_like_id(s: &str) -> bool {
    let parts: Vec<&str> = s.trim().split('-').collect();
    parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12]) && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_hexdigit()))
}
/// The page that helps with a failed sign-in, and what to call its button.
pub fn help(error: &str) -> Option<(&'static str, &'static str)> {
    let has = |s: &str| error.contains(s);
    if has("approved this client ID") { Some(("Ask Mojang to Approve It", APPROVE_ID)) }
    else if has("accept the client ID") { Some(("Open Microsoft's App Page", GET_ID)) }
    else if has("no Xbox profile") { Some(("Create an Xbox Profile", "https://www.xbox.com/live")) }
    else if has("child account") { Some(("Open Microsoft Family", "https://account.microsoft.com/family")) }
    else if has("doesn't own Minecraft") { Some(("Get Minecraft", "https://www.minecraft.net/store/minecraft-java-bedrock-edition-pc")) }
    else { None }
}

#[derive(Deserialize, Clone)]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: String,
    device_code: String,
    interval: u64,
    expires_in: u64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Session {
    pub access: String,
    refresh: String,
    expires: u64,
}

enum Failure { Network(String), Refused(String) }
impl From<Failure> for String {
    fn from(f: Failure) -> String { match f { Failure::Network(s) | Failure::Refused(s) => s } }
}
type Attempt<T> = std::result::Result<T, Failure>;

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() }

fn read(r: std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Attempt<(u16, Value)> {
    let mut r = r.map_err(|e| Failure::Network(format!("Couldn't reach the sign-in service: {e}")))?;
    let status = r.status().as_u16();
    if status >= 500 {
        return Err(Failure::Network("The sign-in service is having trouble. Try again soon.".into()));
    }
    Ok((status, r.body_mut().read_json().unwrap_or(Value::Null)))
}
fn form(url: &str, fields: &[(&str, &str)]) -> Attempt<(u16, Value)> {
    read(net::agent().post(url).config().http_status_as_error(false).build().send_form(fields.iter().copied()))
}
fn post(url: &str, body: Value) -> Attempt<(u16, Value)> {
    read(net::agent().post(url).config().http_status_as_error(false).build()
        .header("Accept", "application/json").send_json(body))
}
fn text(v: &Value, k: &str) -> Attempt<String> {
    v[k].as_str().map(Into::into).ok_or_else(|| Failure::Refused("The sign-in service sent an unexpected answer".into()))
}

pub fn begin(client: &str) -> Result<DeviceCode> {
    let (status, v) = form(&format!("{LOGIN}/devicecode"), &[("client_id", client), ("scope", SCOPE)])?;
    if status != 200 {
        return Err("Microsoft didn't accept the client ID. Check it in Settings.".into());
    }
    serde_json::from_value(v).context("Unexpected answer from Microsoft")
}

pub fn finish(client: &str, code: &DeviceCode, cancelled: impl Fn() -> bool) -> Result<Account> {
    let (end, mut wait) = (now() + code.expires_in, code.interval.max(1));
    while now() < end {
        for _ in 0..wait * 5 {
            if cancelled() { return Err(net::CANCELLED.into()); }
            std::thread::sleep(Duration::from_millis(200));
        }
        let (status, v) = match form(&format!("{LOGIN}/token"), &[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", client),
            ("device_code", &code.device_code),
        ]) {
            Ok(x) => x,
            Err(Failure::Network(_)) => continue,
            Err(e) => return Err(e.into()),
        };
        if status == 200 {
            return complete(&v);
        }
        match v["error"].as_str() {
            Some("authorization_pending") => {}
            Some("slow_down") => wait += 5,
            Some("authorization_declined") => return Err("Sign-in was declined".into()),
            _ => break,
        }
    }
    Err("The code expired. Start again to get a new one.".into())
}

/// What the QR code holds. Microsoft's own page fills the code in when it is part of the address.
pub fn code_link(c: &DeviceCode) -> String {
    let page = c.verification_uri.trim_end_matches('/');
    if page == "https://www.microsoft.com/link" { format!("{page}?otc={}", c.user_code) } else { page.into() }
}
/// A QR code as RGBA pixels, with the width of the square. The white edge is part of the standard.
pub fn qr(text: &str) -> Option<(Vec<u8>, usize)> {
    const EDGE: i32 = 4;
    const DOT: i32 = 8;
    let q = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium).ok()?;
    let side = (q.size() + EDGE * 2) * DOT;
    let px = (0..side * side).flat_map(|i| {
        let v = if q.get_module(i % side / DOT - EDGE, i / side / DOT - EDGE) { 0 } else { 255 };
        [v, v, v, 255]
    }).collect();
    Some((px, side as usize))
}

pub fn random_hex() -> String {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("the system gives random numbers");
    net::hex(&b)
}
fn base64_url(b: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    b.chunks(3).flat_map(|c| {
        let n = (c[0] as usize) << 16 | (*c.get(1).unwrap_or(&0) as usize) << 8 | *c.get(2).unwrap_or(&0) as usize;
        (0..=c.len()).map(move |i| ABC[n >> (18 - 6 * i) & 63] as char)
    }).collect()
}
fn escape(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
fn unescape(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(if b[i] == b'+' { b' ' } else { b[i] }));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Sign-in that goes through the browser and comes back by itself. Microsoft sends the browser to a
/// port on this computer that only Glint listens to. The verifier (PKCE) makes the answer useless to others.
pub struct Browser { pub url: String, client: String, redirect: String, verifier: String, state: String, listener: TcpListener }
impl Browser {
    pub fn new(client: &str) -> Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).context("Couldn't get ready for the browser")?;
        listener.set_nonblocking(true).context("Couldn't get ready for the browser")?;
        let port = listener.local_addr().context("Couldn't get ready for the browser")?.port();
        let (redirect, verifier, state) = (format!("http://localhost:{port}"), random_hex(), random_hex());
        let url = format!("{LOGIN}/authorize?client_id={}&response_type=code&redirect_uri={}&scope={}&state={state}&code_challenge={}&code_challenge_method=S256&prompt=select_account",
            escape(client), escape(&redirect), escape(SCOPE), base64_url(&Sha256::digest(&verifier)));
        Ok(Self { url, client: client.into(), redirect, verifier, state, listener })
    }
    pub fn finish(self, cancelled: impl Fn() -> bool) -> Result<Account> {
        let code = self.wait(cancelled)?;
        let (status, v) = form(&format!("{LOGIN}/token"), &[
            ("grant_type", "authorization_code"), ("client_id", &self.client), ("code", &code),
            ("redirect_uri", &self.redirect), ("code_verifier", &self.verifier), ("scope", SCOPE),
        ])?;
        if status != 200 { return Err("Microsoft didn't finish the sign-in. Try the code instead.".into()); }
        complete(&v)
    }
    fn wait(&self, cancelled: impl Fn() -> bool) -> Result<String> {
        let end = now() + 900;
        while now() < end {
            if cancelled() { return Err(net::CANCELLED.into()); }
            match self.listener.accept() {
                Ok((stream, _)) => if let Some(answer) = self.answer(stream) { return answer; },
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
        Err("Sign-in took too long. Start again.".into())
    }
    /// None for anything that isn't Microsoft's answer to this very request, such as a page icon.
    fn answer(&self, mut s: TcpStream) -> Option<Result<String>> {
        s.set_nonblocking(false).ok()?;
        s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
        let (mut b, mut n) = ([0; 8192], 0);
        while n < b.len() && !b[..n].contains(&b'\n') {
            match s.read(&mut b[n..]) { Ok(0) | Err(_) => break, Ok(m) => n += m }
        }
        let line = String::from_utf8_lossy(&b[..n]).lines().next().unwrap_or_default().to_string();
        let query = line.strip_prefix("GET /?").and_then(|l| l.split(' ').next()).unwrap_or_default();
        let get = |k: &str| query.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('=')).map(unescape);
        let known = get("state").as_deref() == Some(&self.state);
        let out = match (known, get("code"), get("error")) {
            (true, Some(c), _) => Some(Ok(c)),
            (true, _, Some(e)) => Some(Err(if e == "access_denied" { "Sign-in was declined".into() } else { "Microsoft didn't finish the sign-in. Try the code instead.".to_string() })),
            _ => None,
        };
        let (status, text) = match &out {
            Some(Ok(_)) => ("200 OK", "You can close this page and go back to Glint."),
            Some(Err(_)) => ("200 OK", "That didn't work. Go back to Glint and try again."),
            None => ("404 Not Found", "Nothing here."),
        };
        let page = format!("<!doctype html><meta charset=utf-8><title>Glint</title><body style=\"font:20px system-ui;background:#1c1c20;color:#fff;display:grid;place-items:center;height:90vh\"><p>{text}</p>");
        let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
        out
    }
}
fn complete(ms: &Value) -> Result<Account> {
    let session = minecraft(ms)?;
    let account = profile(&session)?;
    store(&account.uuid, &session)?;
    Ok(account)
}

/// Microsoft token → Xbox Live → XSTS → Minecraft.
fn minecraft(ms: &Value) -> Attempt<Session> {
    let (_, xbl) = post("https://user.auth.xboxlive.com/user/authenticate", json!({
        "Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com",
                        "RpsTicket": format!("d={}", text(ms, "access_token")?) },
        "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT" }))?;
    let (status, xsts) = post("https://xsts.auth.xboxlive.com/xsts/authorize", json!({
        "Properties": { "SandboxId": "RETAIL", "UserTokens": [text(&xbl, "Token")?] },
        "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT" }))?;
    if status != 200 {
        return Err(Failure::Refused(match xsts["XErr"].as_u64() {
            Some(2148916233) => "This Microsoft account has no Xbox profile yet",
            Some(2148916235) => "Xbox Live isn't available in this account's region",
            Some(2148916238) => "This is a child account. An adult has to add it to a Microsoft family first.",
            _ => "Xbox Live refused the sign-in",
        }.into()));
    }
    let hash = text(&xsts["DisplayClaims"]["xui"][0], "uhs")?;
    let (status, mc) = post("https://api.minecraftservices.com/authentication/login_with_xbox", json!({
        "identityToken": format!("XBL3.0 x={hash};{}", text(&xsts, "Token")?) }))?;
    if status == 403 {
        return Err(Failure::Refused("Mojang hasn't approved this client ID yet".into()));
    }
    Ok(Session {
        access: text(&mc, "access_token")?,
        refresh: text(ms, "refresh_token")?,
        expires: now() + mc["expires_in"].as_u64().unwrap_or(3600),
    })
}

fn profile(s: &Session) -> Attempt<Account> {
    let (status, v) = read(net::agent().get("https://api.minecraftservices.com/minecraft/profile")
        .config().http_status_as_error(false).build()
        .header("Authorization", format!("Bearer {}", s.access)).call())?;
    if status == 404 {
        return Err(Failure::Refused("This account doesn't own Minecraft: Java Edition".into()));
    }
    if let Some(url) = v["skins"].as_array().and_then(|s| s.iter().find(|s| s["state"] == "ACTIVE")).and_then(|s| s["url"].as_str()) {
        save_skin(&text(&v, "id")?, url);
    }
    Ok(Account { kind: Kind::Microsoft, name: text(&v, "name")?, uuid: text(&v, "id")? })
}

pub fn skin_path(uuid: &str) -> std::path::PathBuf {
    super::paths::home().join("skins").join(format!("{uuid}.png"))
}
fn save_skin(uuid: &str, url: &str) {
    if let Ok(b) = net::get_bytes(&url.replacen("http://", "https://", 1)) {
        let _ = super::paths::write(&skin_path(uuid), &b);
    }
}

/// Changes the skin other players see. Only Mojang's own service can, so it takes a Microsoft account.
pub fn upload_skin(client: Option<&str>, account: &Account, png: &[u8], slim: bool) -> Result<()> {
    if account.kind != Kind::Microsoft { return Err("Only Microsoft accounts can change their Minecraft skin here.".into()); }
    let s = session(client, account)?;
    let edge = format!("glint{}", random_hex());
    let (status, v) = read(net::agent().post("https://api.minecraftservices.com/minecraft/profile/skins")
        .config().http_status_as_error(false).build()
        .header("Authorization", format!("Bearer {}", s.access))
        .header("Content-Type", format!("multipart/form-data; boundary={edge}"))
        .send(&skin_form(&edge, png, slim)[..]))?;
    match status {
        200 | 204 => {
            // Shows it here straight away, without waiting for the next sign-in.
            let _ = super::paths::write(&skin_path(&account.uuid), png);
            Ok(())
        }
        401 => Err("Sign in to this account again".into()),
        429 => Err("Minecraft only allows a few skin changes in a short time. Try again in a few minutes.".into()),
        _ => Err(v["errorMessage"].as_str().map_or("Minecraft didn't accept this skin.".to_string(), |e| format!("Minecraft didn't accept this skin: {e}"))),
    }
}
fn skin_form(edge: &str, png: &[u8], slim: bool) -> Vec<u8> {
    let variant = if slim { "slim" } else { "classic" };
    let mut b = format!("--{edge}\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n{variant}\r\n--{edge}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n").into_bytes();
    b.extend_from_slice(png);
    b.extend_from_slice(format!("\r\n--{edge}--\r\n").as_bytes());
    b
}

fn store(uuid: &str, s: &Session) -> Result<()> {
    secrets::set(uuid, &serde_json::to_vec(s).unwrap())
}
pub fn sign_out(uuid: &str) {
    secrets::remove(uuid);
    let _ = std::fs::remove_file(skin_path(uuid));
}

/// A usable access token, refreshed only when the stored one is close to expiring.
pub fn session(client: Option<&str>, account: &Account) -> Result<Session> {
    const AGAIN: &str = "Sign in to this account again";
    let old: Session = secrets::get(&account.uuid)
        .and_then(|b| serde_json::from_slice(&b).ok()).ok_or(AGAIN)?;
    if old.expires > now() + 600 {
        return Ok(old);
    }
    let client = client.ok_or("Add your Microsoft client ID in Settings")?;
    let refreshed = form(&format!("{LOGIN}/token"), &[
        ("grant_type", "refresh_token"), ("client_id", client), ("refresh_token", &old.refresh), ("scope", SCOPE),
    ]).and_then(|(status, v)| if status == 200 { minecraft(&v) } else { Err(Failure::Refused(AGAIN.into())) });
    match refreshed {
        Ok(s) => { store(&account.uuid, &s)?; Ok(s) }
        // No internet: single-player still works with the old token.
        Err(Failure::Network(_)) => Ok(old),
        Err(Failure::Refused(e)) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_skin_upload_has_two_parts() {
        let b = skin_form("edge", b"\x89PNG", true);
        let s = String::from_utf8_lossy(&b);
        assert!(s.starts_with("--edge\r\n") && s.ends_with("\r\n--edge--\r\n") && s.matches("--edge").count() == 3);
        assert!(s.contains("name=\"variant\"\r\n\r\nslim\r\n") && b.windows(8).any(|w| w == b"\r\n\r\n\x89PNG"));
        assert!(upload_skin(None, &Account::offline("Nobody").unwrap(), &[], false).is_err());
    }
    #[test]
    fn browser_answers() {
        // The example from the PKCE standard, RFC 7636.
        assert_eq!(base64_url(&Sha256::digest("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(unescape(&escape("a b/ü&%")), "a b/ü&%");
        assert_eq!(unescape("100%"), "100%");
        let b = Browser::new("id").unwrap();
        assert!(b.url.starts_with("https://login.microsoftonline.com/") && b.url.contains("redirect_uri=http%3A%2F%2Flocalhost%3A"));
        let (port, state) = (b.listener.local_addr().unwrap().port(), b.state.clone());
        let visit = move |path: String| {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(s, "GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            out
        };
        let t = std::thread::spawn(move || {
            assert!(visit("/favicon.ico".into()).contains("404"));
            assert!(visit("/?code=stolen&state=wrong".into()).contains("404"));
            assert!(visit(format!("/?code=M.C1%2Ex%21&state={state}")).contains("go back to Glint"));
        });
        assert_eq!(b.wait(|| false).unwrap(), "M.C1.x!");
        t.join().unwrap();
        assert!(Browser::new("id").unwrap().wait(|| true).is_err());
    }
    #[test]
    fn code_in_a_qr() {
        let c = |u: &str| DeviceCode { user_code: "ABCD1234".into(), verification_uri: u.into(), device_code: String::new(), interval: 5, expires_in: 900 };
        assert_eq!(code_link(&c("https://www.microsoft.com/link")), "https://www.microsoft.com/link?otc=ABCD1234");
        assert_eq!(code_link(&c("https://microsoft.com/devicelogin")), "https://microsoft.com/devicelogin");
        let (px, side) = qr("https://www.microsoft.com/link?otc=ABCD1234").unwrap();
        assert_eq!(px.len(), side * side * 4);
        assert!(px[0] == 255 && px[(side * 32 + 32) * 4] == 0);
    }
    #[test]
    fn knows_a_client_id_and_where_to_get_help() {
        assert!(looks_like_id(" 01234567-89ab-cdef-0123-456789ABCDEF "));
        assert!(!looks_like_id("") && !looks_like_id("01234567-89ab-cdef-0123-456789abcde") && !looks_like_id("0123456g-89ab-cdef-0123-456789abcdef"));
        // Every sentence `help` looks for must really be one of the errors in this file.
        let source = include_str!("auth.rs");
        for e in ["Mojang hasn't approved this client ID yet", "Microsoft didn't accept the client ID", "This Microsoft account has no Xbox profile yet", "This is a child account.", "This account doesn't own Minecraft: Java Edition"] {
            assert!(help(e).is_some_and(|h| h.1.starts_with("https://")), "{e}");
            assert!(source.matches(e).count() >= 2, "{e}");
        }
        assert!(help("Sign-in was declined").is_none());
    }
}
