// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Puts the program's icon and version details into hipparchus.exe on
//! Windows, so Explorer, the Start menu and the taskbar show the icon and
//! the file's properties name the program. Windows' resource compiler
//! (rc.exe, from the Windows SDK) compiles them; it is found through the
//! SDK's environment, the PATH or the SDK's usual folder. Without it the
//! program builds with no icon, with a warning, unless
//! HIPPARCHUS_REQUIRE_ICON is set, as the release build sets it.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let icon = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/brand/hipparchus.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-env-changed=HIPPARCHUS_REQUIRE_ICON");
    let windows = env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let msvc = env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc");
    if !(windows && msvc) {
        return;
    }
    if let Err(problem) = embed(&icon) {
        if env::var_os("HIPPARCHUS_REQUIRE_ICON").is_some() {
            panic!("the program's icon could not be added: {problem}");
        }
        println!("cargo:warning=hipparchus.exe is built without its icon: {problem}");
    }
}

/// Writes the resource script, compiles it, and links the result into
/// the program.
fn embed(icon: &Path) -> Result<(), String> {
    let out = PathBuf::from(env::var("OUT_DIR").map_err(|e| e.to_string())?);
    let icon = icon.canonicalize().map_err(|e| format!("{}: {e}", icon.display()))?;
    let script = out.join("hipparchus.rc");
    std::fs::write(&script, resource_script(&icon)).map_err(|e| format!("{}: {e}", script.display()))?;
    let res = out.join("hipparchus.res");
    let rc = find_rc().ok_or("rc.exe, the Windows SDK's resource compiler, was not found")?;
    let status = Command::new(&rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res)
        .arg(&script)
        .status()
        .map_err(|e| format!("{}: {e}", rc.display()))?;
    if !status.success() {
        return Err(format!("{} failed: {status}", rc.display()));
    }
    println!("cargo:rustc-link-arg-bins={}", res.display());
    Ok(())
}

/// The icon, and the version details Explorer shows in the file's
/// properties.
fn resource_script(icon: &Path) -> String {
    let version = env!("CARGO_PKG_VERSION");
    let numbers: Vec<u16> = version
        .split(['.', '-', '+'])
        .take(3)
        .map(|part| part.parse().unwrap_or(0))
        .chain(std::iter::repeat(0))
        .take(4)
        .collect();
    let comma = numbers.iter().map(u16::to_string).collect::<Vec<_>>().join(",");
    // A path in a resource script is a C string: its backslashes doubled.
    let icon = icon.display().to_string().replace("\\\\?\\", "").replace('\\', "\\\\");
    format!(
        r#"1 ICON "{icon}"

1 VERSIONINFO
FILEVERSION {comma}
PRODUCTVERSION {comma}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Shreyas"
      VALUE "FileDescription", "Hipparchus, a planetarium and sky planner"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "hipparchus"
      VALUE "LegalCopyright", "Copyright (C) 2026 Shreyas. GNU GPL version 3 or later."
      VALUE "OriginalFilename", "hipparchus.exe"
      VALUE "ProductName", "Hipparchus"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    )
}

/// rc.exe: from the SDK's environment (set by its developer shells), on
/// the PATH, or in the newest SDK in its usual folder.
fn find_rc() -> Option<PathBuf> {
    if let (Some(bin), Some(version)) = (env::var_os("WindowsSdkBinPath"), env::var_os("WindowsSDKVersion")) {
        let rc = PathBuf::from(bin).join(PathBuf::from(version)).join("x64").join("rc.exe");
        if rc.is_file() {
            return Some(rc);
        }
    }
    if let Some(path) = env::var_os("PATH")
        && let Some(rc) = env::split_paths(&path).map(|dir| dir.join("rc.exe")).find(|rc| rc.is_file())
    {
        return Some(rc);
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&kits).ok()?.flatten().map(|e| e.path()).collect();
    versions.sort();
    versions.into_iter().rev().map(|v| v.join("x64").join("rc.exe")).find(|rc| rc.is_file())
}
