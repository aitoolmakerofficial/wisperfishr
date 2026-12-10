//! Embeds the build version as `RUSTYFISH_VERSION` (Semantic Versioning 2.0.0).
//!
//! - On a release commit tagged `v<Cargo version>`, clean tree: `0.2.0`
//! - N commits after that tag:                                  `0.2.0+N.g<hash>`
//! - No matching tag yet:                                         `0.2.0+g<hash>`
//! - Uncommitted changes add `.dirty`:                            `0.2.0+3.g<hash>.dirty`
//! - No git available (e.g. building from a source archive):      `0.2.0`
//!
//! Build metadata (after `+`) does not change version precedence, so a dev build is never
//! mistaken for a newer release.
//!
//! On Windows (MSVC) it also links the WhisperFish R icon and version information, compiled with
//! `rc.exe` from the newest Windows SDK; without the SDK the executable is built without them.
//!
//! Release notes `whats-new/<version>.<language>.md` are embedded as `OUT_DIR/whats_new.rs`.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let pkg = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let version = git_version(&pkg).unwrap_or_else(|| pkg.clone());
    println!("cargo:rustc-env=RUSTYFISH_VERSION={version}");
    println!("cargo:rerun-if-changed=Cargo.toml");
    for p in [".git/HEAD", ".git/index", ".git/refs/tags", ".git/refs/heads", ".git/packed-refs"] {
        println!("cargo:rerun-if-changed={p}");
    }
    if let Err(e) = embed_release_notes() {
        println!("cargo:warning=release notes not embedded: {e}");
    }
    let windows_msvc = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if windows_msvc {
        if let Err(e) = windows_resources(&pkg, &version) {
            println!("cargo:warning=building without the WhisperFish R icon: {e}");
        }
    }
}

fn embed_release_notes() -> Result<(), String> {
    let dir = Path::new(&std::env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?).join("whats-new");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut entries = Vec::new();
    if let Ok(read) = std::fs::read_dir(&dir) {
        for path in read.flatten().map(|e| e.path()) {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            let Some(stem) = name.strip_suffix(".md") else { continue };
            let Some((version, lang)) = stem.rsplit_once('.') else { continue };
            println!("cargo:rerun-if-changed={}", path.display());
            entries.push(format!("    ({version:?}, {lang:?}, include_str!({:?})),\n", path.display().to_string()));
        }
    }
    entries.sort();
    let out = Path::new(&std::env::var("OUT_DIR").map_err(|e| e.to_string())?).join("whats_new.rs");
    let code = format!("pub(super) static NOTES: &[(&str, &str, &str)] = &[\n{}];\n", entries.concat());
    std::fs::write(out, code).map_err(|e| e.to_string())
}

fn windows_resources(pkg: &str, version: &str) -> Result<(), String> {
    let ico = Path::new(&std::env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?)
        .join("assets/brand/whisperfish-r.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    let out = PathBuf::from(std::env::var("OUT_DIR").map_err(|e| e.to_string())?);
    let nums: Vec<u16> = pkg.split('.').map(|n| n.parse().unwrap_or(0)).chain(std::iter::repeat(0)).take(3).collect();
    let (a, b, c) = (nums[0], nums[1], nums[2]);
    let rc = format!(
        r#"1 ICON "{ico}"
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
      VALUE "FileDescription", "WhisperFish R"
      VALUE "ProductName", "WhisperFish R"
      VALUE "FileVersion", "{pkg}"
      VALUE "ProductVersion", "{version}"
      VALUE "InternalName", "rustyfish"
      VALUE "OriginalFilename", "rustyfish.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
        ico = ico.display().to_string().replace('\\', "\\\\"),
    );
    let rc_path = out.join("app.rc");
    let res_path = out.join("app.res");
    std::fs::write(&rc_path, rc).map_err(|e| e.to_string())?;
    let rc_exe = find_rc_exe().ok_or("rc.exe not found in Windows Kits 10")?;
    let status = Command::new(&rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&res_path)
        .arg(&rc_path)
        .status()
        .map_err(|e| format!("{}: {e}", rc_exe.display()))?;
    if !status.success() {
        return Err(format!("{} failed ({status})", rc_exe.display()));
    }
    println!("cargo:rustc-link-arg-bins={}", res_path.display());
    Ok(())
}

fn find_rc_exe() -> Option<PathBuf> {
    let base = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(base).ok()?.flatten().map(|e| e.path()).collect();
    versions.sort();
    versions.into_iter().rev().map(|v| v.join("x64").join("rc.exe")).find(|p| p.is_file())
}

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn git_version(pkg: &str) -> Option<String> {
    let hash = git(&["rev-parse", "--short=7", "HEAD"])?;
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
    let since_tag = git(&["rev-list", "--count", &format!("v{pkg}..HEAD")]);

    let mut meta: Vec<String> = Vec::new();
    match since_tag.as_deref() {
        Some("0") => {}
        Some(n) => {
            meta.push(n.to_owned());
            meta.push(format!("g{hash}"));
        }
        None => meta.push(format!("g{hash}")),
    }
    if dirty {
        meta.push("dirty".into());
    }
    Some(if meta.is_empty() { pkg.to_owned() } else { format!("{pkg}+{}", meta.join(".")) })
}
