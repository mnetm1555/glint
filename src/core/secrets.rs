//! Sign-ins, kept in the macOS keychain, the Linux desktop's password store, or a file only the Windows user can decrypt.
#[cfg(unix)]
const SERVICE: &str = "app.glint.launcher";

#[cfg(target_os = "macos")]
mod store {
    use super::{SERVICE, super::{Context, Result}};
    use security_framework::passwords::{delete_generic_password, get_generic_password, set_generic_password};

    pub fn set(key: &str, secret: &[u8]) -> Result<()> {
        set_generic_password(SERVICE, key, secret).context("Couldn't save the sign-in to your keychain")
    }
    pub fn get(key: &str) -> Option<Vec<u8>> { get_generic_password(SERVICE, key).ok() }
    pub fn remove(key: &str) { let _ = delete_generic_password(SERVICE, key); }
}

/// Uses `secret-tool` from libsecret, which GNOME Keyring and KWallet both answer.
#[cfg(target_os = "linux")]
mod store {
    use super::{SERVICE, super::{Context, Result}};
    use std::{io::Write, process::{Command, Stdio}};

    fn tool(verb: &str, key: &str) -> Command {
        let mut c = Command::new("secret-tool");
        c.arg(verb);
        if verb == "store" { c.arg("--label=Glint sign-in"); }
        c.args(["service", SERVICE, "account", key]).stdin(Stdio::null()).stderr(Stdio::null());
        c
    }
    /// The secret goes through stdin, because other programs can read a command's arguments.
    pub fn set(key: &str, secret: &[u8]) -> Result<()> {
        const FAILED: &str = "Couldn't save the sign-in to your password store";
        let mut child = tool("store", key).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().context(FAILED)?;
        let sent = child.stdin.take().unwrap().write_all(secret);
        let status = child.wait().context(FAILED)?;
        sent.context(FAILED)?;
        if status.success() { Ok(()) } else { Err(FAILED.into()) }
    }
    pub fn get(key: &str) -> Option<Vec<u8>> {
        let out = tool("lookup", key).output().ok()?;
        (out.status.success() && !out.stdout.is_empty()).then_some(out.stdout)
    }
    pub fn remove(key: &str) { let _ = tool("clear", key).status(); }
}
/// Windows' credential store holds 2.5 KB per entry, which is less than a sign-in needs. So this
/// encrypts a file with a key that Windows ties to the user's account.
#[cfg(windows)]
mod store {
    use super::super::{Context, Result, paths};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};

    fn file(key: &str) -> Result<std::path::PathBuf> { paths::join(&paths::root().join("sign-ins"), key) }
    fn convert(data: &[u8], encrypt: bool) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len().try_into().ok()?, pbData: data.as_ptr().cast_mut() };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
        // SAFETY: Windows only reads `input`, and `out` points to memory it allocated, freed here once.
        unsafe {
            let ok = if encrypt { CryptProtectData(&input, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) }
                else { CryptUnprotectData(&input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) };
            if ok == 0 || out.pbData.is_null() { return None; }
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            LocalFree(out.pbData.cast());
            Some(v)
        }
    }
    pub fn set(key: &str, secret: &[u8]) -> Result<()> {
        let locked = convert(secret, true).ok_or("Windows couldn't encrypt the sign-in")?;
        paths::write(&file(key)?, &locked).context("Couldn't save the sign-in")
    }
    pub fn get(key: &str) -> Option<Vec<u8>> { convert(&std::fs::read(file(key).ok()?).ok()?, false) }
    pub fn remove(key: &str) { if let Ok(f) = file(key) { let _ = std::fs::remove_file(f); } }

    #[cfg(test)]
    #[test]
    fn encrypts_and_reads_back() {
        let locked = convert(b"token", true).unwrap();
        assert!(!locked.windows(5).any(|w| w == b"token"));
        assert_eq!(convert(&locked, false).unwrap(), b"token");
    }
}
pub use store::{get, remove, set};
