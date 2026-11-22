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

use std::process::Command;

fn main() {
    let pkg = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let version = git_version(&pkg).unwrap_or_else(|| pkg.clone());
    println!("cargo:rustc-env=RUSTYFISH_VERSION={version}");
    println!("cargo:rerun-if-changed=Cargo.toml");
    for p in [".git/HEAD", ".git/index", ".git/refs/tags", ".git/refs/heads", ".git/packed-refs"] {
        println!("cargo:rerun-if-changed={p}");
    }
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
