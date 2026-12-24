//! What the window asks of the desktop: fonts, the Trash, and opening files, folders and pages.
#[cfg(target_os = "linux")]
mod imp {
    use eframe::egui::FontData;
    use std::{collections::HashSet, path::Path, process::{Command, Stdio}};
    pub const TRASH: &str = "Trash";

    /// Mod names come in many scripts. The system's own fonts cover the ones Inter doesn't.
    pub fn system_fonts() -> Vec<(String, FontData)> {
        let mut seen = HashSet::new();
        ["th", "zh-cn", "ja", "ko", "ar", "he", "hi"].iter().filter_map(|lang| {
            let out = Command::new("fc-match").args(["-f", "%{file}\n%{index}", &format!("sans:lang={lang}")]).output().ok()?;
            let out = String::from_utf8(out.stdout).ok()?;
            let (file, index) = out.split_once('\n')?;
            // The upper half of the index picks a named style of a variable font.
            let index = index.trim().parse::<u32>().ok()? & 0xffff;
            if !seen.insert((file.to_string(), index)) { return None; }
            let mut d = FontData::from_owned(std::fs::read(file).ok()?);
            d.index = index;
            Some((lang.to_string(), d))
        }).collect()
    }


    /// Shows a file, folder or page in the desktop's own app.
    pub fn open_with_desktop(target: impl AsRef<std::ffi::OsStr>) {
        let target = target.as_ref().to_owned();
        std::thread::spawn(move || {
            let _ = Command::new("xdg-open").arg(target).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        });
    }
    pub fn trash(p: &Path) -> Result<(), String> {
        let out = Command::new("gio").arg("trash").arg("--").arg(p).output().map_err(|e| format!("Couldn't reach the Trash: {e}"))?;
        if out.status.success() { Ok(()) } else { Err(format!("Couldn't move it to the Trash: {}", String::from_utf8_lossy(&out.stderr).trim())) }
    }
}

#[cfg(windows)]
mod imp {
    use eframe::egui::FontData;
    use std::{ffi::OsStr, os::windows::ffi::OsStrExt, path::{Path, PathBuf}, ptr::{null, null_mut}};
    use windows_sys::Win32::UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL};
    pub const TRASH: &str = "Recycle Bin";

    /// Mod names come in many scripts. The system's own fonts cover the ones Inter doesn't.
    pub fn system_fonts() -> Vec<(String, FontData)> {
        let dir = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("Fonts");
        ["LeelawUI.ttf", "msyh.ttc", "YuGothR.ttc", "malgun.ttf", "segoeui.ttf", "Nirmala.ttc", "Nirmala.ttf"].iter()
            .filter_map(|f| Some((f.to_string(), FontData::from_owned(std::fs::read(dir.join(f)).ok()?)))).collect()
    }

    fn wide(s: &OsStr, zeros: usize) -> Vec<u16> { s.encode_wide().chain(std::iter::repeat_n(0, zeros)).collect() }

    /// Shows a file, folder or page in the app Windows uses for it.
    pub fn open_with_desktop(target: impl AsRef<OsStr>) {
        let target = target.as_ref();
        let is_page = target.to_string_lossy().contains("://");
        let target = if is_page { wide(target, 1) } else { wide(Path::new(target).components().collect::<PathBuf>().as_os_str(), 1) };
        std::thread::spawn(move || unsafe { ShellExecuteW(null_mut(), null(), target.as_ptr(), null(), null(), SW_SHOWNORMAL); });
    }
    pub fn trash(p: &Path) -> Result<(), String> {
        // This call wants backslashes, and a list that ends with two zeros.
        let path: PathBuf = p.components().collect();
        let from = wide(path.as_os_str(), 2);
        let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: from.as_ptr(),
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING) as u16, ..Default::default() };
        let code = unsafe { SHFileOperationW(&mut op) };
        if code == 0 && op.fAnyOperationsAborted == 0 { Ok(()) } else { Err(format!("Couldn't move it to the Recycle Bin (code {code}). Close any program that is using it.")) }
    }
}
pub use imp::*;
