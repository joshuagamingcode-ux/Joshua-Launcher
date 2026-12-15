//! Intel XeSS runtime handling for the launcher.
//!
//! larp loads `libxess.dll` from `LARP_XESS_PATH`, else `xess\` beside the
//! program, else `%LOCALAPPDATA%\JoshuaLauncher\xess`. This module fills that
//! download folder two ways:
//!
//! - Download: the official Intel XeSS SDK release zip from Intel's GitHub,
//!   checked against its pinned SHA-256, with `libxess.dll`, `libxess_fg.dll`
//!   and `libxell.dll` extracted into `%LOCALAPPDATA%\JoshuaLauncher\xess`.
//!   WinHTTP and the in-process ZIP reader do the work: no `curl.exe` or
//!   `tar.exe` is started (starting them from the launcher can fail with
//!   "request not supported" on some systems).
//! - Import: copy `libxess.dll` (and its neighbors) from a folder the user
//!   chooses, such as an OptiScaler or ILION-86 installation.
//!
//! Nothing of Intel's is stored in this repository or shipped with the
//! launcher; only the user's own copy is used.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::null;

use windows_sys::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WinHttpSetTimeouts,
};

use super::home;

pub(super) const SDK_VERSION: &str = "3.0.2";
const SDK_HOST: &str = "github.com";
const SDK_PATH: &str = "/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip";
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

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn last_error() -> std::io::Error {
    std::io::Error::last_os_error()
}

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: a WinHTTP handle this module opened, closed once.
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// Downloads `https://host/path` with WinHTTP (follows redirects and the
/// system proxy) into memory, reporting `(bytes so far, total bytes)`.
fn http_get(
    host: &str,
    path: &str,
    mut progress: impl FnMut(usize, Option<usize>),
) -> Result<Vec<u8>, String> {
    let agent = wide(&format!("Joshua Launcher/{}", super::update::current()));
    // Automatic proxy (WPAD/PAC) where Windows has it; the registry's proxy
    // configuration otherwise.
    // SAFETY: a terminated agent string and null proxy arguments.
    let mut session = unsafe {
        WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        )
    };
    if session.is_null() {
        // SAFETY: as above.
        session = unsafe {
            WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                null(),
                null(),
                0,
            )
        };
    }
    if session.is_null() {
        return Err(format!("WinHTTP could not start: {}", last_error()));
    }
    let session = Handle(session);
    // SAFETY: our session handle; timeouts in milliseconds.
    unsafe {
        WinHttpSetTimeouts(session.0, 30_000, 30_000, 60_000, 120_000);
    }
    let host_w = wide(host);
    // SAFETY: a terminated host name; HTTPS port 443.
    let connect = unsafe { WinHttpConnect(session.0, host_w.as_ptr(), 443, 0) };
    if connect.is_null() {
        return Err(format!("WinHTTP could not connect to {host}: {}", last_error()));
    }
    let connect = Handle(connect);
    let verb = wide("GET");
    let path_w = wide(path);
    // SAFETY: terminated verb and path strings, null version/referrer/types.
    let request = unsafe {
        WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    if request.is_null() {
        return Err(format!("WinHTTP could not open the request: {}", last_error()));
    }
    let request = Handle(request);
    // GitHub's release download redirects to its object storage: follow it.
    let policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
    // SAFETY: our request handle and a DWORD option value.
    unsafe {
        WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&policy as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }
    // SAFETY: our request handle; a GET with no extra headers or body.
    if unsafe { WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) } == 0 {
        return Err(format!("WinHTTP could not send the request: {}", last_error()));
    }
    // SAFETY: our request handle.
    if unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) } == 0 {
        return Err(format!("WinHTTP could not receive the answer: {}", last_error()));
    }
    let mut status: u32 = 0;
    let mut len = std::mem::size_of::<u32>() as u32;
    // SAFETY: our request handle, a DWORD output and its byte length.
    if unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut len,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(format!("WinHTTP gave no status: {}", last_error()));
    }
    if status != 200 {
        return Err(format!("GitHub answered HTTP {status}"));
    }
    let mut content_length: u32 = 0;
    let mut content_len = std::mem::size_of::<u32>() as u32;
    // SAFETY: our request handle, a DWORD output and its byte length.
    let total = (unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut content_length as *mut u32).cast(),
            &mut content_len,
            std::ptr::null_mut(),
        )
    } != 0
        && content_length > 0)
        .then_some(content_length as usize);
    let mut out = Vec::new();
    progress(0, total);
    loop {
        let mut available: u32 = 0;
        // SAFETY: our request handle and an output DWORD.
        if unsafe { WinHttpQueryDataAvailable(request.0, &mut available) } == 0 {
            return Err(format!(
                "WinHTTP could not read the download: {}",
                last_error()
            ));
        }
        if available == 0 {
            break;
        }
        let take = available.min(64 * 1024) as usize;
        let start = out.len();
        out.resize(start + take, 0);
        let mut got: u32 = 0;
        // SAFETY: our request handle, a buffer of `take` bytes and an output count.
        if unsafe {
            WinHttpReadData(
                request.0,
                out[start..].as_mut_ptr().cast(),
                take as u32,
                &mut got,
            )
        } == 0
        {
            return Err(format!(
                "WinHTTP could not read the download: {}",
                last_error()
            ));
        }
        if got == 0 {
            out.truncate(start);
            break;
        }
        out.truncate(start + got as usize);
        progress(out.len(), total);
    }
    Ok(out)
}

/// SHA-256 of `data`, lower-case hex.
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bits = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    bytes
        .get(at..at + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// One entry's bytes out of a ZIP archive (stored or raw-deflated).
fn zip_entry(zip: &[u8], wanted: &str) -> Result<Option<Vec<u8>>, String> {
    let tail = zip.len().saturating_sub(65_557);
    let eocd = (tail..zip.len().saturating_sub(21))
        .rev()
        .find(|&i| zip.get(i..i + 4) == Some(b"PK\x05\x06"))
        .ok_or("not a ZIP archive")?;
    let entries = u16_at(zip, eocd + 10).ok_or("short ZIP directory")? as usize;
    let cd_off = u32_at(zip, eocd + 16).ok_or("short ZIP directory")? as usize;
    if entries == u16::MAX as usize || cd_off == u32::MAX as usize {
        return Err("ZIP64 archive not supported".to_owned());
    }
    let mut pos = cd_off;
    for _ in 0..entries {
        if zip.get(pos..pos + 4) != Some(b"PK\x01\x02") {
            return Err("bad ZIP central directory".to_owned());
        }
        let method = u16_at(zip, pos + 10).ok_or("bad ZIP entry")?;
        let comp_size = u32_at(zip, pos + 20).ok_or("bad ZIP entry")? as usize;
        let uncomp_size = u32_at(zip, pos + 24).ok_or("bad ZIP entry")? as usize;
        let name_len = u16_at(zip, pos + 28).ok_or("bad ZIP entry")? as usize;
        let extra_len = u16_at(zip, pos + 30).ok_or("bad ZIP entry")? as usize;
        let comment_len = u16_at(zip, pos + 32).ok_or("bad ZIP entry")? as usize;
        let local_off = u32_at(zip, pos + 42).ok_or("bad ZIP entry")? as usize;
        let name = zip
            .get(pos + 46..pos + 46 + name_len)
            .ok_or("bad ZIP entry name")?;
        let next = pos + 46 + name_len + extra_len + comment_len;
        if name == wanted.as_bytes() {
            if zip.get(local_off..local_off + 4) != Some(b"PK\x03\x04") {
                return Err("bad ZIP local header".to_owned());
            }
            let l_name = u16_at(zip, local_off + 26).ok_or("bad ZIP local header")? as usize;
            let l_extra = u16_at(zip, local_off + 28).ok_or("bad ZIP local header")? as usize;
            let start = local_off + 30 + l_name + l_extra;
            let data = zip
                .get(start..start + comp_size)
                .ok_or("truncated ZIP entry")?;
            let out = match method {
                0 => data.to_vec(),
                8 => {
                    if uncomp_size == 0 {
                        Vec::new()
                    } else {
                        let mut state = zlib_rs::Inflate::new(false, 15);
                        let mut out = vec![0u8; uncomp_size];
                        let (mut in_pos, mut out_pos) = (0usize, 0usize);
                        loop {
                            if out_pos == out.len() {
                                let mut extra = [0u8; 1];
                                let status = state
                                    .decompress(&data[in_pos..], &mut extra, zlib_rs::InflateFlush::NoFlush)
                                    .map_err(|_| "corrupt compressed data".to_owned())?;
                                if status != zlib_rs::Status::StreamEnd {
                                    return Err("compressed entry is longer than its header says".to_owned());
                                }
                                break;
                            }
                            let status = state
                                .decompress(&data[in_pos..], &mut out[out_pos..], zlib_rs::InflateFlush::NoFlush)
                                .map_err(|_| "corrupt compressed data".to_owned())?;
                            let ni = state.total_in() as usize;
                            let no = state.total_out() as usize;
                            match status {
                                zlib_rs::Status::StreamEnd => {
                                    out.truncate(no);
                                    break;
                                }
                                zlib_rs::Status::Ok if ni != in_pos || no != out_pos => {
                                    in_pos = ni;
                                    out_pos = no;
                                }
                                _ => return Err("corrupt compressed data".to_owned()),
                            }
                        }
                        out
                    }
                }
                other => return Err(format!("unsupported ZIP compression method {other}")),
            };
            if out.len() != uncomp_size {
                return Err("ZIP entry size differs from its header".to_owned());
            }
            return Ok(Some(out));
        }
        pos = next;
    }
    Ok(None)
}

/// Downloads the official Intel XeSS SDK zip with WinHTTP, checks its SHA-256
/// and extracts the three runtime DLLs into the launcher's xess folder.
pub(super) fn download(
    progress: impl FnMut(usize, Option<usize>),
) -> Result<Outcome, Failure> {
    let fail = Failure::Other;
    let dir = download_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| fail(format!("{}: {e}", dir.display())))?;
    let zip = http_get(SDK_HOST, SDK_PATH, progress)
        .map_err(|e| fail(format!("GitHub download failed: {e}")))?;
    let hash = sha256_hex(&zip);
    if hash != SDK_SHA256 {
        return Err(fail(format!(
            "the download is not the Intel XeSS SDK {SDK_VERSION} published (SHA-256 differs)"
        )));
    }
    let mut copied = Vec::new();
    for name in std::iter::once(REQUIRED).chain(NEIGHBORS.iter().copied()) {
        let entry = format!("bin/{name}");
        let bytes = zip_entry(&zip, &entry)
            .map_err(|e| fail(format!("the Intel XeSS archive could not be read: {e}")))?;
        let Some(bytes) = bytes else {
            if name == REQUIRED {
                return Err(fail(format!(
                    "the Intel XeSS archive has no {entry}"
                )));
            }
            continue;
        };
        let to = dir.join(name);
        std::fs::write(&to, &bytes).map_err(|e| fail(format!("{}: {e}", to.display())))?;
        copied.push(name);
    }
    if !dir.join(REQUIRED).is_file() {
        return Err(fail(format!(
            "the archive had no {REQUIRED}; nothing was installed"
        )));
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
    fn sha256_matches_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn zip_entry_reads_a_stored_and_a_deflated_member() {
        // A small archive with two members: "bin/stored.txt" and "bin/packed.txt"
        // (raw deflate of "hello hello hello hello").
        fn crc32(data: &[u8]) -> u32 {
            let mut c = 0xffff_ffffu32;
            for &b in data {
                c ^= u32::from(b);
                for _ in 0..8 {
                    c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
                }
            }
            !c
        }
        let stored = b"plain".to_vec();
        let plain = b"hello hello hello hello".to_vec();
        // Fixed-Huffman deflate block produced by hand: BFINAL=1, BTYPE=01,
        // then literals; easier to get from zlib_rs's compressor would tie the
        // test to the implementation, so use a stored-deflate block instead.
        let mut packed = Vec::new();
        packed.push(0x01); // BFINAL=1, BTYPE=00 (stored)
        packed.extend_from_slice(&(plain.len() as u16).to_le_bytes());
        packed.extend_from_slice(&(!(plain.len() as u16)).to_le_bytes());
        packed.extend_from_slice(&plain);
        let mut zip = Vec::new();
        let mut central = Vec::new();
        for (name, data, method, comp) in [
            ("bin/stored.txt", stored.as_slice(), 0u16, stored.as_slice()),
            ("bin/packed.txt", plain.as_slice(), 8u16, packed.as_slice()),
        ] {
            let off = zip.len() as u32;
            zip.extend_from_slice(b"PK\x03\x04");
            zip.extend_from_slice(&20u16.to_le_bytes());
            zip.extend_from_slice(&0u16.to_le_bytes());
            zip.extend_from_slice(&method.to_le_bytes());
            zip.extend_from_slice(&0u16.to_le_bytes());
            zip.extend_from_slice(&0u16.to_le_bytes());
            zip.extend_from_slice(&crc32(data).to_le_bytes());
            zip.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            zip.extend_from_slice(&(data.len() as u32).to_le_bytes());
            zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
            zip.extend_from_slice(&0u16.to_le_bytes());
            zip.extend_from_slice(name.as_bytes());
            zip.extend_from_slice(comp);
            central.extend_from_slice(b"PK\x01\x02");
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&method.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&crc32(data).to_le_bytes());
            central.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&off.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let cd_off = zip.len() as u32;
        let cd_len = central.len() as u32;
        zip.extend_from_slice(&central);
        zip.extend_from_slice(b"PK\x05\x06");
        zip.extend_from_slice(&[0, 0, 0, 0]);
        zip.extend_from_slice(&2u16.to_le_bytes());
        zip.extend_from_slice(&2u16.to_le_bytes());
        zip.extend_from_slice(&cd_len.to_le_bytes());
        zip.extend_from_slice(&cd_off.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        assert_eq!(zip_entry(&zip, "bin/stored.txt").unwrap(), Some(stored));
        assert_eq!(zip_entry(&zip, "bin/packed.txt").unwrap(), Some(plain));
        assert_eq!(zip_entry(&zip, "bin/missing.dll").unwrap(), None);
    }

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
