//! Ely.by accounts. Ely.by speaks Mojang's old sign-in protocol, and authlib-injector makes Minecraft
//! ask Ely.by's servers for sessions and skins.
use super::{Context, Result, auth, config::{Account, Kind}, net, paths, secrets};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

const SERVER: &str = "https://authserver.ely.by/auth";
pub const REGISTER: &str = "https://account.ely.by/register";
/// One known version, so a changed download is never run.
const AGENT: &str = "https://authlib-injector.yushi.moe/artifact/56/authlib-injector-1.2.8.jar";
const AGENT_SHA256: &str = "9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10";
const AGAIN: &str = "Sign in to this Ely.by account again";

#[derive(Serialize, Deserialize)]
struct Session { access: String, client: String }
pub enum Failed { NeedsCode, Other(String) }

fn key(uuid: &str) -> String { format!("ely-{uuid}") }
fn store(uuid: &str, s: &Session) -> Result<()> { secrets::set(&key(uuid), &serde_json::to_vec(s).unwrap()) }
/// Status and answer, or None when Ely.by can't be reached.
fn ask(path: &str, body: Value) -> Option<(u16, Value)> {
    let mut r = net::agent().post(format!("{SERVER}/{path}")).config().http_status_as_error(false).build().send_json(body).ok()?;
    let status = r.status().as_u16();
    (status < 500).then(|| (status, r.body_mut().read_json().unwrap_or(Value::Null)))
}
fn refusal(v: &Value) -> Failed {
    let e = v["errorMessage"].as_str().unwrap_or_default();
    if e.contains("two factor") { Failed::NeedsCode }
    else if e.contains("Invalid credentials") { Failed::Other("The name, password or code is wrong".into()) }
    else if e.is_empty() { Failed::Other("Ely.by refused the sign-in".into()) }
    else { Failed::Other(format!("Ely.by says: {e}")) }
}
fn account(v: &Value) -> Option<(Account, String)> {
    let p = &v["selectedProfile"];
    let (uuid, name) = (p["id"].as_str()?.replace('-', ""), p["name"].as_str()?);
    // The ID becomes part of a file name.
    if uuid.len() != 32 || !uuid.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    Some((Account { kind: Kind::Ely, name: name.into(), uuid }, v["accessToken"].as_str()?.into()))
}

/// The password goes to Ely.by and nowhere else, and isn't kept.
pub fn sign_in(name: &str, password: &str, code: &str) -> std::result::Result<Account, Failed> {
    let client = auth::random_hex();
    // Ely.by takes the two-factor code as part of the password.
    let password = if code.trim().is_empty() { password.to_string() } else { format!("{password}:{}", code.trim()) };
    let (status, v) = ask("authenticate", json!({ "username": name.trim(), "password": password, "clientToken": client }))
        .ok_or_else(|| Failed::Other("Couldn't reach Ely.by. Try again soon.".into()))?;
    if status != 200 { return Err(refusal(&v)); }
    let (a, access) = account(&v).ok_or_else(|| Failed::Other("Ely.by sent an unexpected answer".into()))?;
    store(&a.uuid, &Session { access, client }).map_err(Failed::Other)?;
    save_skin(&a);
    Ok(a)
}
fn save_skin(a: &Account) {
    if let Ok(b) = net::get_bytes(&format!("https://skinsystem.ely.by/skins/{}.png", a.name)) {
        let _ = paths::write(&auth::skin_path(&a.uuid), &b);
    }
}
pub fn sign_out(uuid: &str) {
    if let Some(s) = secrets::get(&key(uuid)).and_then(|b| serde_json::from_slice::<Session>(&b).ok()) {
        std::thread::spawn(move || ask("invalidate", json!({ "accessToken": s.access, "clientToken": s.client })));
    }
    secrets::remove(&key(uuid));
    let _ = std::fs::remove_file(auth::skin_path(uuid));
}

/// A working token and the agent that makes Minecraft use it. Without internet there is no agent,
/// because it asks Ely.by at every start; single-player still works.
pub fn session(a: &Account) -> Result<(String, Option<PathBuf>)> {
    let old: Session = secrets::get(&key(&a.uuid)).and_then(|b| serde_json::from_slice(&b).ok()).ok_or(AGAIN)?;
    match ask("validate", json!({ "accessToken": old.access })) {
        None => return Ok((old.access, None)),
        Some((200..=299, _)) => return Ok((old.access, Some(agent()?))),
        _ => {}
    }
    match ask("refresh", json!({ "accessToken": old.access, "clientToken": old.client })) {
        None => Ok((old.access, None)),
        Some((200, v)) => {
            let access = v["accessToken"].as_str().ok_or(AGAIN)?.to_string();
            store(&a.uuid, &Session { access: access.clone(), client: old.client })?;
            Ok((access, Some(agent()?)))
        }
        Some(_) => Err(AGAIN.into()),
    }
}
fn genuine(b: &[u8]) -> bool { net::hex(&Sha256::digest(b)) == AGENT_SHA256 }
fn agent() -> Result<PathBuf> {
    let path = paths::libraries().join("authlib-injector-1.2.8.jar");
    if std::fs::read(&path).is_ok_and(|b| genuine(&b)) { return Ok(path); }
    let b = net::get_bytes(AGENT)?;
    if !genuine(&b) { return Err("The download that Ely.by accounts need arrived damaged. Try again.".into()); }
    paths::write(&path, &b).context("Couldn't save a download")?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_answers() {
        let v = json!({ "accessToken": "t", "selectedProfile": { "id": "ffc8fdc9-5824-509e-8a57-c99b940fb996", "name": "Erick" } });
        let (a, t) = account(&v).unwrap();
        assert_eq!((a.kind, a.name.as_str(), a.uuid.as_str(), t.as_str()), (Kind::Ely, "Erick", "ffc8fdc95824509e8a57c99b940fb996", "t"));
        assert!(account(&json!({ "accessToken": "t", "selectedProfile": { "id": "../../../../../../../../../../x/", "name": "a" } })).is_none());
        assert!(matches!(refusal(&json!({ "errorMessage": "Account protected with two factor auth." })), Failed::NeedsCode));
        assert!(matches!(refusal(&json!({ "errorMessage": "Invalid credentials. Invalid username or password." })), Failed::Other(e) if e.contains("wrong")));
    }
    /// Needs the internet: GLINT_HOME=/some/empty/folder cargo test ely_for_real -- --ignored
    #[test]
    #[ignore]
    fn ely_for_real() {
        assert!(matches!(sign_in("glint-test-nobody", "wrong", ""), Err(Failed::Other(e)) if e.contains("wrong")));
        let p = agent().unwrap();
        assert!(genuine(&std::fs::read(&p).unwrap()));
        std::fs::write(&p, b"changed").unwrap();
        assert!(genuine(&std::fs::read(agent().unwrap()).unwrap()));
    }
}
