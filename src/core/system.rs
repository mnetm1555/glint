//! The small things that differ between macOS, Linux and Windows.
use std::{ffi::OsStr, path::Path, process::Command};

/// Between the entries of a Java class path.
pub const SEPARATOR: &str = if cfg!(windows) { ";" } else { ":" };
/// Java's program inside Mojang's download. On Windows, `javaw` is the one without a console window.
pub const JAVA: &str = if cfg!(windows) { "bin/javaw.exe" } else { "bin/java" };

/// A helper program that doesn't flash a console window on Windows.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

#[cfg(unix)]
pub fn make_executable(p: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755))
}
#[cfg(windows)]
pub fn make_executable(_: &Path) -> std::io::Result<()> { Ok(()) }

#[cfg(unix)]
pub fn link(target: impl AsRef<Path>, at: &Path) -> std::io::Result<()> { std::os::unix::fs::symlink(target, at) }
/// A folder junction, because symbolic links need administrator rights on Windows.
#[cfg(windows)]
pub fn link(target: impl AsRef<Path>, at: &Path) -> std::io::Result<()> {
    let ok = command("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(target.as_ref()).output()?.status.success();
    if ok { Ok(()) } else { Err(std::io::Error::other("Windows couldn't link the folder")) }
}

/// The signal that ended a program, where the system has signals.
pub fn signal(s: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    return std::os::unix::process::ExitStatusExt::signal(&s).unwrap_or(0);
    #[cfg(windows)]
    { let _ = s; 0 }
}
