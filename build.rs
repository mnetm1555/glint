//! Puts the icon and version into the Windows program. Uses Zig's resource compiler, which
//! `cargo zigbuild` already needs.
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo::rerun-if-changed=assets/glint.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let icon = env::current_dir().unwrap().join("assets/glint.ico");
    let v = env!("CARGO_PKG_VERSION");
    let n = v.replace('.', ",");
    let text = format!(r#"1 ICON "{}"
1 VERSIONINFO
FILEVERSION {n},0
PRODUCTVERSION {n},0
FILETYPE 0x1L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "Glint"
      VALUE "ProductName", "Glint"
      VALUE "FileVersion", "{v}"
      VALUE "ProductVersion", "{v}"
      VALUE "OriginalFilename", "Glint.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#, icon.display().to_string().replace('\\', "\\\\"));
    let (rc, res) = (out.join("glint.rc"), out.join("glint.res"));
    fs::write(&rc, text).unwrap();
    let ok = Command::new("zig").args(["rc", "/:auto-includes", "none", "--"]).arg(&rc).arg(&res).status().is_ok_and(|s| s.success());
    if ok { println!("cargo::rustc-link-arg-bins={}", res.display()); }
    else { println!("cargo::warning=Zig isn't available, so Glint.exe has no icon"); }
}
