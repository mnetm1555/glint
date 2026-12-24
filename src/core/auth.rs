//! Microsoft sign-in with a device code: the password is only ever typed in the browser.
use super::{Context, Result, config::{Account, Kind}, net, secrets};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LOGIN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const SCOPE: &str = "XboxLive.signin offline_access";

/// Baked in with `GLINT_CLIENT_ID=… cargo build`, or typed into Settings.
pub fn client_id(setting: &str) -> Option<String> {
    let id = if setting.trim().is_empty() { option_env!("GLINT_CLIENT_ID").unwrap_or("") } else { setting.trim() };
    (!id.is_empty()).then(|| id.to_string())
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
            let session = minecraft(&v)?;
            let account = profile(&session)?;
            store(&account.uuid, &session)?;
            return Ok(account);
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
            Some(2148916233) => "This Microsoft account has no Xbox profile. Create one at xbox.com first.",
            Some(2148916235) => "Xbox Live isn't available in this account's region",
            Some(2148916238) => "This is a child account. An adult has to add it to a Microsoft family first.",
            _ => "Xbox Live refused the sign-in",
        }.into()));
    }
    let hash = text(&xsts["DisplayClaims"]["xui"][0], "uhs")?;
    let (status, mc) = post("https://api.minecraftservices.com/authentication/login_with_xbox", json!({
        "identityToken": format!("XBL3.0 x={hash};{}", text(&xsts, "Token")?) }))?;
    if status == 403 {
        return Err(Failure::Refused("Mojang hasn't approved this client ID yet. Apply at aka.ms/mce-reviewappid.".into()));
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
    super::paths::root().join("skins").join(format!("{uuid}.png"))
}
fn save_skin(uuid: &str, url: &str) {
    if let Ok(b) = net::get_bytes(&url.replacen("http://", "https://", 1)) {
        let _ = super::paths::write(&skin_path(uuid), &b);
    }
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
