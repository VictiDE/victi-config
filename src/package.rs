//! What looks and plugins share as folders and packages: walking a folder
//! that holds only plain files and folders, within caps, and the content
//! hash their approvals are bound to (victi-session's docs/looks.md, §4 and
//! §5; docs/plugins.md, §6).

use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use sha2::{Digest, Sha256};

/// How much a folder may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    pub file: u64,
    pub total: u64,
    pub entries: usize,
    /// What it is called in messages ("look", "plugin").
    pub what: &'static str,
}

/// One file of a look or a plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Relative, with `/`.
    pub path: String,
    pub size: u64,
    pub executable: bool,
}

/// The files of a folder, in path order. Refuses links, special files,
/// names that are not plain, and anything past the caps.
pub fn walk(dir: &Path, caps: &Caps) -> Result<Vec<Entry>, String> {
    let mut out = Vec::new();
    let mut total = 0u64;
    walk_into(dir, "", 0, caps, &mut out, &mut total)?;
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

fn walk_into(
    dir: &Path,
    rel: &str,
    depth: usize,
    caps: &Caps,
    out: &mut Vec<Entry>,
    total: &mut u64,
) -> Result<(), String> {
    if depth > 16 {
        return Err(format!("{rel}: more than 16 folders deep"));
    }
    let rd = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for ent in rd {
        let ent = ent.map_err(|e| e.to_string())?;
        let name = ent.file_name();
        let name = name
            .to_str()
            .ok_or_else(|| format!("{rel}: a name that is not UTF-8"))?
            .to_owned();
        if name.chars().any(char::is_control) || name.contains('\\') {
            return Err(format!("{rel}{name}: a name with control characters or '\\'"));
        }
        let path = format!("{rel}{name}");
        let meta = fs::symlink_metadata(ent.path()).map_err(|e| format!("{path}: {e}"))?;
        let ft = meta.file_type();
        if ft.is_symlink() {
            return Err(format!(
                "{path}: a symbolic link (a {} holds only files and folders)",
                caps.what
            ));
        }
        if ft.is_dir() {
            walk_into(&ent.path(), &format!("{path}/"), depth + 1, caps, out, total)?;
        } else if ft.is_file() {
            if meta.len() > caps.file {
                return Err(format!("{path}: larger than {} MiB", caps.file >> 20));
            }
            *total += meta.len();
            if *total > caps.total {
                return Err(format!("the {} is larger than {} MiB", caps.what, caps.total >> 20));
            }
            out.push(Entry {
                path,
                size: meta.len(),
                executable: meta.permissions().mode() & 0o111 != 0,
            });
            if out.len() > caps.entries {
                return Err(format!("more than {} files", caps.entries));
            }
        } else {
            return Err(format!("{path}: not a regular file or a folder"));
        }
    }
    Ok(())
}

/// SHA-256 of a file, as lower-case hex.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Files that are not the look's content: the package's own manifest and signature.
pub fn is_package_file(path: &str) -> bool {
    path == "files.sha256" || path == "files.sha256.minisig"
}

/// The content hash of a look or a plugin: SHA-256 over each file's path, executable
/// bit and SHA-256, in path order (the package's own files left out).
pub fn content_hash(dir: &Path, entries: &[Entry]) -> Result<String, String> {
    let mut h = Sha256::new();
    for e in entries.iter().filter(|e| !is_package_file(&e.path)) {
        let fh = sha256_file(&dir.join(&e.path))?;
        h.update(e.path.as_bytes());
        h.update([0, u8::from(e.executable), 0]);
        h.update(fh.as_bytes());
        h.update(b"\n");
    }
    Ok(hex(&h.finalize()))
}
