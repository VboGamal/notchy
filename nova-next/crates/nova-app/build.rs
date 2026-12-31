// The exe's own resources: the app's icon (resource 1: Explorer, the taskbar, the windows) and its
// version info (name, publisher, version), from build/icon.ico and this package's version.
use std::{env, fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../..");
    let icon = root.join("build").join("icon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    // (1.8.7) the main thread's stack: 8 MB instead of Windows' 1 MB. Running out of it ends the
    // app with no panic and no log line (Partner Center's FAIL_FAST c0000409); the pages, the
    // widgets and the COM callbacks all run deep on this one thread. It's only reserved, not used.
    println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    // Windows' N editions come without Media Foundation, and an exe that names it among what it needs
    // doesn't open there: loaded at its first use, which is the recorder's (notchy-native record.rs)
    if env::var("CARGO_PKG_NAME").unwrap() == "notchy-native" {
        for arg in ["/DELAYLOAD:mfplat.dll", "/DELAYLOAD:mfreadwrite.dll", "delayimp.lib"] {
            println!("cargo:rustc-link-arg-bins={arg}");
        }
    }
    let v = env::var("CARGO_PKG_VERSION").unwrap();
    let n: Vec<u32> = v.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    let (a, b, c) = (n.first().copied().unwrap_or(0), n.get(1).copied().unwrap_or(0), n.get(2).copied().unwrap_or(0));
    // rc takes forward slashes
    let icon_path = icon.to_string_lossy().replace('\\', "/");
    let rc = format!(
        r#"1 ICON "{icon_path}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},0
PRODUCTVERSION {a},{b},{c},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Notchy"
      VALUE "FileDescription", "Notchy"
      VALUE "FileVersion", "{v}"
      VALUE "InternalName", "Notchy"
      VALUE "LegalCopyright", "Copyright (C) 2026 AmerTech (Nova Island), (C) 2026 Ahmad Gamal Eldin (Notchy). GPL v3."
      VALUE "OriginalFilename", "notchy.exe"
      VALUE "ProductName", "Notchy"
      VALUE "ProductVersion", "{v}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("app.rc");
    fs::write(&out, rc).unwrap();
    embed_resource::compile(&out, embed_resource::NONE).manifest_optional().unwrap();
}
