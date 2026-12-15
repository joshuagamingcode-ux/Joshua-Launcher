//! Intel XeSS runtime handling for the launcher.
//!
//! larp loads `libxess.dll` from `LARP_XESS_PATH`, else `xess\` beside the
//! program, else `%LOCALAPPDATA%\JoshuaLauncher\xess`. This module fills that
//! download folder two ways:
//!
//! - Download: the official Intel XeSS SDK release zip from Intel's GitHub,
//!   checked against its pinned SHA-256, with `libxess.dll`, `libxess_fg.dll`
//!   and `libxell.dll` extracted into `%LOCALAPPDATA%\JoshuaLauncher\xess`.
//! - Import: copy `libxess.dll` (and its neighbors) from a folder the user
//!   chooses, such as an OptiScaler or ILION-86 installation.
//!
//! Nothing of Intel's is stored in this repository or shipped with the
//! launcher; only the user's own copy is used.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::home;
use super::update::{sha256_of, system32};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub(super) const SDK_VERSION: &str = "3.0.2";
const SDK_URL: &str = "https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip";
const SDK_SHA256: &str = "88b8a373f30e33f3558a77a93e634f11b8132fc3047ea1a8edeead32b8471990";
const REQUIRED: &str = "libxess.dll";
const NEIGHBORS: [&str; 2] = ["libxess_fg.dll", "libxell.dll"];

/// The launcher's download folder for XeSS.
pub(super) fn download_dir() -> Result<PathBuf, String> {
    home()
        .map(|h| h.join("xess"))
        .map_err(|e| format!("no LOCALAPPDATA: {e}"))
}

/// Where the runtime is installed now (the same order larp looks in).
pub(super) fn presence() -> Result<PathBuf, String> {
    super::xess_folder().ok_or_else(|| {
        download_dir()
            .map(|d| d.display().to_string())
            .unwrap_or_else(|_| "%LOCALAPPDATA%\\JoshuaLauncher\\xess".to_owned())
    })
}

/// What a successful download or import put in place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Downloaded {
        dir: PathBuf,
        files: Vec<&'static str>,
    },
    Imported {
        from: PathBuf,
        dir: PathBuf,
        files: Vec<&'static str>,
    },
}

/// Why an install did not happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Failure {
    /// No `libxess.dll` was found in the chosen folder or its direct children.
    MissingDll {
        searched: PathBuf,
        target: String,
    },
    /// Any other error, already phrased.
    Other(String),
}

impl From<String> for Failure {
    fn from(text: String) -> Self {
        Failure::Other(text)
    }
}

/// Downloads the official Intel XeSS SDK zip, checks it and extracts the
/// three runtime DLLs into the launcher's xess folder.
pub(super) fn download() -> Result<Outcome, Failure> {
    let fail = |why: String| Failure::Other(why);
    let dir = download_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| fail(format!("{}: {e}", dir.display())))?;
    let stamp = std::process::id();
    let zip = std::env::temp_dir().join(format!("JoshuaLauncher-XeSS-{SDK_VERSION}-{stamp}.zip"));
    let unpack = std::env::temp_dir().join(format!("JoshuaLauncher-XeSS-{SDK_VERSION}-{stamp}"));
    let cleanup = |zip: &Path, unpack: &Path| {
        let _ = std::fs::remove_file(zip);
        let _ = std::fs::remove_dir_all(unpack);
    };
    let _ = std::fs::remove_file(&zip);
    let _ = std::fs::remove_dir_all(&unpack);

    let status = Command::new(system32("curl.exe"))
        .args(["-fL", "--retry", "2", "--max-time", "900", "-o"])
        .arg(&zip)
        .arg(SDK_URL)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| fail(format!("curl could not start: {e}")))?;
    if !status.success() {
        cleanup(&zip, &unpack);
        return Err(fail("the Intel XeSS download did not finish".to_owned()));
    }
    match sha256_of(&zip) {
        Ok(hash) if hash == SDK_SHA256 => {}
        Ok(_) => {
            cleanup(&zip, &unpack);
            return Err(fail(
                "the download is not the Intel XeSS SDK 3.0.2 published (SHA-256 differs)".to_owned(),
            ));
        }
        Err(e) => {
            cleanup(&zip, &unpack);
            return Err(fail(e));
        }
    }

    std::fs::create_dir_all(&unpack).map_err(|e| fail(format!("{}: {e}", unpack.display())))?;
    let members: Vec<String> = std::iter::once(REQUIRED.to_owned())
        .chain(NEIGHBORS.iter().map(|n| (*n).to_owned()))
        .map(|n| format!("bin/{n}"))
        .collect();
    let status = Command::new(system32("tar.exe"))
        .arg("-xf")
        .arg(&zip)
        .arg("-C")
        .arg(&unpack)
        .args(&members)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| fail(format!("tar could not start: {e}")))?;
    if !status.success() {
        cleanup(&zip, &unpack);
        return Err(fail("the Intel XeSS archive could not be extracted".to_owned()));
    }
    let mut copied = Vec::new();
    for name in std::iter::once(REQUIRED).chain(NEIGHBORS.iter().copied()) {
        let from = unpack.join("bin").join(name);
        if !from.is_file() {
            continue;
        }
        let to = dir.join(name);
        std::fs::copy(&from, &to).map_err(|e| fail(format!("{}: {e}", to.display())))?;
        copied.push(name);
    }
    cleanup(&zip, &unpack);
    if !dir.join(REQUIRED).is_file() {
        return Err(fail(format!("the archive had no {REQUIRED}; nothing was installed")));
    }
    Ok(Outcome::Downloaded { dir, files: copied })
}

/// Finds `name` in `root` or in a direct child folder (`bin`, `xess`,
/// `OptiScaler`, ...): OptiScaler/ILION layouts keep the DLLs one level down.
fn locate(root: &Path, name: &str) -> Option<PathBuf> {
    let direct = root.join(name);
    if direct.is_file() {
        return Some(direct);
    }
    let mut children: Vec<PathBuf> = std::fs::read_dir(root)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    children.sort();
    for child in children {
        let candidate = child.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Copies the runtime DLLs from `from` (or a direct child folder such as
/// `bin`) into the launcher's xess folder. `libxess.dll` is required.
pub(super) fn import_from(from: &Path) -> Result<Outcome, Failure> {
    let source = locate(from, REQUIRED).ok_or_else(|| Failure::MissingDll {
        searched: from.to_path_buf(),
        target: download_dir()
            .map(|d| d.display().to_string())
            .unwrap_or_else(|_| "%LOCALAPPDATA%\\JoshuaLauncher\\xess".to_owned()),
    })?;
    let folder = source.parent().unwrap_or(from);
    let dir = download_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let same = folder
        .canonicalize()
        .ok()
        .zip(dir.canonicalize().ok())
        .is_some_and(|(a, b)| a == b);
    let mut copied = Vec::new();
    for name in std::iter::once(REQUIRED).chain(NEIGHBORS.iter().copied()) {
        let candidate = folder.join(name);
        if !candidate.is_file() {
            continue;
        }
        if !same {
            let to = dir.join(name);
            std::fs::copy(&candidate, &to).map_err(|e| format!("{}: {e}", to.display()))?;
        }
        copied.push(name);
    }
    if !dir.join(REQUIRED).is_file() {
        return Err(Failure::Other(format!(
            "{REQUIRED} could not be copied into {}",
            dir.display()
        )));
    }
    Ok(Outcome::Imported {
        from: folder.to_path_buf(),
        dir,
        files: copied,
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locate_finds_a_direct_or_one_level_dll() {
        let base = std::env::temp_dir().join(format!("joshua-xess-locate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let sub = base.join("bin");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join(REQUIRED), b"x").unwrap();
        assert_eq!(locate(&base, REQUIRED), Some(sub.join(REQUIRED)));
        assert_eq!(locate(&base, "missing.dll"), None);
        let _ = std::fs::remove_dir_all(&base);
    }
}
