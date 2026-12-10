//! The four files: read, parsed with `toml_edit`, validated with
//! victi-config, written atomically, watched, undone.
//!
//! Nothing is written that victi-config would refuse, and nothing is written
//! over a file that changed since it was read: see `docs/architecture.md`,
//! "Writing a file".

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::{ConfigError, ConfigFile, LimenConfig, MetatorConfig, SharedConfig, ShellConfig, load_str};
use toml_edit::DocumentMut;

use super::edit::{self, KeyPath, Op};

/// Which file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Victi,
    Metator,
    Limen,
    Shell,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Victi, Kind::Metator, Kind::Limen, Kind::Shell];

    pub fn file_name(self) -> &'static str {
        match self {
            Kind::Victi => SharedConfig::FILE_NAME,
            Kind::Metator => MetatorConfig::FILE_NAME,
            Kind::Limen => LimenConfig::FILE_NAME,
            Kind::Shell => ShellConfig::FILE_NAME,
        }
    }

    pub fn defaults(self) -> &'static str {
        match self {
            Kind::Victi => SharedConfig::DEFAULTS_TOML,
            Kind::Metator => MetatorConfig::DEFAULTS_TOML,
            Kind::Limen => LimenConfig::DEFAULTS_TOML,
            Kind::Shell => ShellConfig::DEFAULTS_TOML,
        }
    }

    /// The text a writer starts the file from when there is none yet: a
    /// short header and `version = N` ([`crate::new_file_text`]).
    pub fn new_file(self) -> String {
        match self {
            Kind::Victi => crate::new_file_text::<SharedConfig>(),
            Kind::Metator => crate::new_file_text::<MetatorConfig>(),
            Kind::Limen => crate::new_file_text::<LimenConfig>(),
            Kind::Shell => crate::new_file_text::<ShellConfig>(),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Victi => "victi",
            Kind::Metator => "metator",
            Kind::Limen => "limen",
            Kind::Shell => "shell",
        }
    }
}

/// What victi-config made of a file. One a file, made when it is read: the
/// size of the largest (shell.toml's, since `[widgets]`) costs nothing here.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Parsed {
    Victi(SharedConfig),
    Metator(MetatorConfig),
    Limen(LimenConfig),
    Shell(ShellConfig),
}

impl Parsed {
    /// The whole value as TOML, every key there with its value (the
    /// defaults for those the file leaves out).
    pub fn to_value(&self) -> toml::Value {
        let v = match self {
            Parsed::Victi(c) => toml::Value::try_from(c),
            Parsed::Metator(c) => toml::Value::try_from(c),
            Parsed::Limen(c) => toml::Value::try_from(c),
            Parsed::Shell(c) => toml::Value::try_from(c),
        };
        v.unwrap_or(toml::Value::Table(Default::default()))
    }
}

/// Validates `text` as the file `kind` (named `path` in errors).
pub fn check(kind: Kind, path: &Path, text: &str) -> Result<Parsed, ConfigError> {
    Ok(match kind {
        Kind::Victi => Parsed::Victi(load_str(path, text)?),
        Kind::Metator => Parsed::Metator(load_str(path, text)?),
        Kind::Limen => Parsed::Limen(load_str(path, text)?),
        Kind::Shell => Parsed::Shell(load_str(path, text)?),
    })
}

/// Whether `op` writes a key of shell.toml that a file of version 1 means
/// differently (`[bar] height`, the dock's icon size and magnification:
/// victi-config's `version_1_readings`).
fn touches_version_1_keys(op: &Op) -> bool {
    use super::edit::Seg;
    let path = |k: &KeyPath| -> bool {
        let words: Vec<&str> =
            k.0.iter()
                .filter_map(|s| match s {
                    Seg::Key(w) => Some(w.as_str()),
                    Seg::Index(_) => None,
                })
                .collect();
        matches!(
            words.as_slice(),
            ["bar"] | ["dock"] | ["bar", "height"] | ["dock", "icon_size" | "magnification"]
        )
    };
    match op {
        Op::Set(k, _) | Op::Remove(k) => path(k),
        Op::Many(ops) => ops.iter().any(touches_version_1_keys),
        _ => false,
    }
}

/// A shell.toml of version 1 (VictiDE 0.2.4 and older) made version 2 in
/// place, every comment kept: each value victi-config reads differently is
/// written as it is read (the bar's whole height becomes the islands'), and
/// `version = 2`. Done before an edit of one of those keys, so the value
/// written is read in the new meaning; other edits leave the file as it is
/// (it is read as it was meant either way).
fn upgrade_shell_version_1(doc: &mut DocumentMut, text: &str) {
    let Ok(table) = text.parse::<toml::Table>() else { return };
    if table.get("version").and_then(toml::Value::as_integer) != Some(1) {
        return;
    }
    let set = |item: &mut toml_edit::Item, v: toml_edit::Value| {
        if let Some(old) = item.as_value_mut() {
            let decor = old.decor().clone();
            *old = v;
            *old.decor_mut() = decor;
        }
    };
    for r in crate::schema::shell::version_1_readings(&table) {
        let new = match &r.value {
            toml::Value::Integer(i) => toml_edit::Value::from(*i),
            toml::Value::Float(f) => toml_edit::Value::from(*f),
            _ => continue,
        };
        if let Some(item) = doc.get_mut(r.table).and_then(|t| t.get_mut(r.key)) {
            set(item, new);
        }
    }
    if let Some(item) = doc.get_mut("version") {
        set(item, toml_edit::Value::from(i64::from(crate::SHELL_VERSION)));
    }
}

/// The defaults of a file, as victi-config has them.
pub fn defaults(kind: Kind) -> Parsed {
    match kind {
        Kind::Victi => Parsed::Victi(SharedConfig::default()),
        Kind::Metator => Parsed::Metator(MetatorConfig::default()),
        Kind::Limen => Parsed::Limen(LimenConfig::default()),
        Kind::Shell => Parsed::Shell(ShellConfig::default()),
    }
}

/// One file.
#[derive(Debug, Clone)]
pub struct Doc {
    pub kind: Kind,
    pub path: PathBuf,
    /// The text last read or written; `None`: there is no file.
    pub text: Option<String>,
    /// The text as a document (`None` when it is not even TOML, or absent).
    pub doc: Option<DocumentMut>,
    /// The last good value (defaults until a file has been valid).
    pub value: Parsed,
    /// What is wrong with the file as it is, if anything.
    pub error: Option<ConfigError>,
}

/// Why a change was not written.
#[derive(Debug, Clone, PartialEq)]
pub enum Refused {
    /// victi-config refused the result: its message.
    Invalid(ConfigError),
    /// The operation does not fit the document (a key that is a table…).
    Edit(String),
    /// The file has errors made outside the program: fix them first.
    Broken(ConfigError),
    /// The file changed on disk since it was read; it has been read again.
    Changed,
    /// It could not be written.
    Io(String),
}

impl Refused {
    pub fn message(&self) -> String {
        match self {
            Refused::Invalid(e) | Refused::Broken(e) => e.message.clone(),
            Refused::Edit(m) | Refused::Io(m) => m.clone(),
            Refused::Changed => "the file changed on disk; it has been read again and the change was not saved".into(),
        }
    }
}

/// A change that was written, for undo.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub kind: Kind,
    pub before: Option<String>,
    pub after: String,
    /// What it was, for a person ("Scheme: Light").
    pub what: String,
}

impl Doc {
    pub fn new(kind: Kind, dir: &Path) -> Doc {
        let mut d = Doc {
            kind,
            path: dir.join(kind.file_name()),
            text: None,
            doc: None,
            value: defaults(kind),
            error: None,
        };
        d.reload();
        d
    }

    /// Reads the file again. Returns whether its text is not the one known.
    pub fn reload(&mut self) -> bool {
        let text = match fs::read_to_string(&self.path) {
            Ok(t) => Some(t),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => {
                let changed = self.error.as_ref().is_none_or(|old| old.message != e.to_string());
                self.error = Some(io_error(&self.path, &e));
                return changed;
            }
        };
        let io_error_before = self.error.as_ref().is_some_and(|e| e.kind == crate::ErrorKind::Io);
        if text == self.text && !io_error_before {
            return false;
        }
        self.take(text);
        true
    }

    fn take(&mut self, text: Option<String>) {
        match &text {
            None => {
                self.doc = None;
                self.value = defaults(self.kind);
                self.error = None;
            }
            Some(t) => {
                self.doc = t.parse::<DocumentMut>().ok();
                match check(self.kind, &self.path, t) {
                    Ok(v) => {
                        self.value = v;
                        self.error = None;
                    }
                    // The last good value stays in force, as in every part.
                    Err(e) => self.error = Some(e),
                }
            }
        }
        self.text = text;
    }

    /// Whether the file exists.
    pub fn exists(&self) -> bool {
        self.text.is_some()
    }

    /// The value at `path` as victi-config has it (the default when the file
    /// leaves it out).
    pub fn value_at(&self, path: &KeyPath) -> Option<toml::Value> {
        lookup(&self.value.to_value(), path).cloned()
    }

    /// The default value at `path`.
    pub fn default_at(&self, path: &KeyPath) -> Option<toml::Value> {
        lookup(&defaults(self.kind).to_value(), path).cloned()
    }

    /// Whether the file itself sets `path`.
    pub fn sets(&self, path: &KeyPath) -> bool {
        self.doc.as_ref().is_some_and(|d| edit::has(d, path))
    }

    /// What `op` would make of the file, validated, without writing.
    pub fn preview(&self, op: &Op) -> Result<(String, Parsed), Refused> {
        if let Some(e) = &self.error {
            return Err(Refused::Broken(e.clone()));
        }
        // A file that is not there yet starts as a short header: it then
        // holds only what was changed, never every default.
        let fresh;
        let base = match self.text.as_deref() {
            Some(t) => t,
            None => {
                fresh = self.kind.new_file();
                fresh.as_str()
            }
        };
        let mut doc: DocumentMut = base
            .parse()
            .map_err(|e: toml_edit::TomlError| Refused::Edit(e.to_string()))?;
        if self.kind == Kind::Shell && touches_version_1_keys(op) {
            upgrade_shell_version_1(&mut doc, base);
        }
        self.apply_seeded(&mut doc, op).map_err(|e| Refused::Edit(e.0))?;
        // An emptied list is made `key = []` first: read without it, the
        // file would have the defaults, and the list would be dropped as
        // being them.
        self.keep_emptied_lists(&mut doc, op).map_err(|e| Refused::Edit(e.0))?;
        self.drop_default_lists(&mut doc, op);
        let text = doc.to_string();
        let parsed = check(self.kind, &self.path, &text).map_err(Refused::Invalid)?;
        Ok((text, parsed))
    }

    /// Applies `op` to `doc`. A step that adds to, removes from or moves in
    /// a list of values the file does not have (`dock.pinned`) starts from
    /// the default list, as the person sees it, not from an empty one: the
    /// file is short, and the list is written only once it is changed.
    fn apply_seeded(&self, doc: &mut DocumentMut, op: &Op) -> Result<(), edit::EditError> {
        match op {
            Op::Many(ops) => ops.iter().try_for_each(|o| self.apply_seeded(doc, o)),
            Op::Append(path, _) | Op::RemoveItem(path, _) | Op::MoveItem(path, _, _) => {
                if !edit::has(doc, path)
                    && let Some(d) = self.default_at(path)
                    && d.as_array().is_some_and(|a| !a.is_empty())
                {
                    edit::apply(doc, &Op::Set(path.clone(), d))?;
                }
                edit::apply(doc, op)
            }
            _ => edit::apply(doc, op),
        }
    }

    /// Takes out of `doc` every list `op` changed that is the default list
    /// again (a shortcut added and removed, a default bound again, a dock
    /// entry taken out and put back): a list in the file replaces every
    /// default, so one that says the same as the defaults says nothing, and
    /// without it the defaults of a later version apply. A list the
    /// operation did not touch stays as the person wrote it, and so does one
    /// with comments of the person's among its entries.
    fn drop_default_lists(&self, doc: &mut DocumentMut, op: &Op) {
        let mut lists = Vec::new();
        lists_changed(op, &mut lists);
        lists.retain(|p| edit::has(doc, p));
        if lists.is_empty() {
            return;
        }
        // What the file says now, as victi-config reads it; a file it
        // refuses is left for the caller's check to report.
        let Ok(now) = check(self.kind, &self.path, &doc.to_string()) else {
            return;
        };
        let now = now.to_value();
        for path in lists {
            let (Some(have), Some(default)) = (lookup(&now, &path), self.default_at(&path)) else {
                continue;
            };
            let unordered = UNORDERED.contains(&(self.kind, path.to_string().as_str()));
            if same_list(have, &default, unordered) && !edit::has_comments(doc, &path, WRITTEN_BY) {
                let _ = edit::apply(doc, &Op::Remove(path));
            }
        }
    }

    /// A list of [`EMPTY_STAYS`] that `op` left with no entry is written
    /// `key = []`: an array of tables with none is not written at all, and
    /// the defaults would come back (every window rule taken out brings the
    /// password managers' back).
    fn keep_emptied_lists(&self, doc: &mut DocumentMut, op: &Op) -> Result<(), edit::EditError> {
        let mut lists = Vec::new();
        lists_changed(op, &mut lists);
        for path in lists {
            if !EMPTY_STAYS.contains(&(self.kind, path.to_string().as_str())) {
                continue;
            }
            let emptied = matches!(edit::get(doc, &path), Some(toml_edit::Item::ArrayOfTables(a)) if a.is_empty());
            if emptied {
                edit::apply(doc, &Op::Remove(path.clone()))?;
                edit::apply(doc, &Op::Set(path, toml::Value::Array(Vec::new())))?;
            }
        }
        Ok(())
    }

    /// Applies `op`, validates it and writes the file. `what` names the
    /// change for undo.
    pub fn apply(&mut self, op: &Op, what: &str) -> Result<Change, Refused> {
        let (text, _) = self.preview(op)?;
        self.write_checked(text, what)
    }

    /// Writes `text` (already validated) if the file on disk is still the
    /// one known.
    fn write_checked(&mut self, text: String, what: &str) -> Result<Change, Refused> {
        let on_disk = match fs::read_to_string(&self.path) {
            Ok(t) => Some(t),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(Refused::Io(e.to_string())),
        };
        if on_disk != self.text {
            self.take(on_disk);
            return Err(Refused::Changed);
        }
        if self.text.as_deref() == Some(text.as_str()) {
            return Ok(Change {
                kind: self.kind,
                before: self.text.clone(),
                after: text,
                what: what.to_owned(),
            });
        }
        write_atomic(&self.path, &text)
            .map_err(|e| Refused::Io(format!("cannot write {}: {e}", self.path.display())))?;
        let before = self.text.clone();
        self.take(Some(text.clone()));
        Ok(Change {
            kind: self.kind,
            before,
            after: text,
            what: what.to_owned(),
        })
    }

    /// Puts back what `change` replaced, if the file is still what it made.
    pub fn undo(&mut self, change: &Change) -> Result<(), Refused> {
        let on_disk = match fs::read_to_string(&self.path) {
            Ok(t) => Some(t),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(Refused::Io(e.to_string())),
        };
        if on_disk.as_deref() != Some(change.after.as_str()) {
            self.take(on_disk);
            return Err(Refused::Changed);
        }
        match &change.before {
            Some(before) => {
                write_atomic(&self.path, before).map_err(|e| Refused::Io(e.to_string()))?;
                self.take(Some(before.clone()));
            }
            None => {
                fs::remove_file(&self.path).map_err(|e| Refused::Io(e.to_string()))?;
                self.take(None);
            }
        }
        Ok(())
    }
}

/// How the comment starts that the interface writes above a list it had to
/// write whole (`iface::with_list`): it goes with the list.
pub const WRITTEN_BY: &str = "# Written by Settings:";

/// The lists whose order says nothing (each shortcut has its own keys, and
/// a default bound again is written at the end): the same entries in
/// another order are the same list.
const UNORDERED: [(Kind, &str); 2] = [(Kind::Metator, "bindings"), (Kind::Metator, "pointer_bindings")];

/// The lists with defaults whose last entry taken out leaves them empty
/// (`key = []`), not the defaults again.
const EMPTY_STAYS: [(Kind, &str); 1] = [(Kind::Metator, "rules")];

/// The lists `op` changes: the one an entry or an item is added to, taken
/// from or moved in, and the one a field of an entry belongs to.
fn lists_changed(op: &Op, out: &mut Vec<KeyPath>) {
    let list = match op {
        Op::Many(ops) => {
            ops.iter().for_each(|o| lists_changed(o, out));
            return;
        }
        Op::Push(p, _, _)
        | Op::RemoveEntry(p, _)
        | Op::MoveEntry(p, _, _)
        | Op::Append(p, _)
        | Op::RemoveItem(p, _)
        | Op::MoveItem(p, _, _) => p.clone(),
        Op::Set(p, _) | Op::Remove(p) => match p.0.iter().position(|s| matches!(s, edit::Seg::Index(_))) {
            Some(i) => KeyPath(p.0[..i].to_vec()),
            None => return,
        },
    };
    if !out.contains(&list) {
        out.push(list);
    }
}

/// Whether two lists say the same: the same values in the same order, or
/// in any order when `unordered`.
fn same_list(a: &toml::Value, b: &toml::Value, unordered: bool) -> bool {
    let (Some(a), Some(b)) = (a.as_array(), b.as_array()) else {
        return false;
    };
    if !unordered {
        return a == b;
    }
    let sorted = |l: &[toml::Value]| {
        let mut v: Vec<String> = l.iter().map(|e| e.to_string()).collect();
        v.sort();
        v
    };
    a.len() == b.len() && sorted(a) == sorted(b)
}

fn io_error(path: &Path, e: &io::Error) -> ConfigError {
    ConfigError {
        file: path.to_owned(),
        line: None,
        column: None,
        kind: crate::ErrorKind::Io,
        message: e.to_string(),
    }
}

/// The value at `path` inside a TOML value.
pub fn lookup<'a>(v: &'a toml::Value, path: &KeyPath) -> Option<&'a toml::Value> {
    let mut cur = v;
    for s in &path.0 {
        cur = match s {
            edit::Seg::Key(k) => cur.as_table()?.get(k)?,
            edit::Seg::Index(i) => cur.as_array()?.get(*i)?,
        };
    }
    Some(cur)
}

/// Writes `text` to `path` so that a reader sees the old file or the new
/// one, never part of either: a temporary file in the same directory, the
/// old file's mode, flushed to disk, renamed over it, the directory flushed.
/// A symbolic link is written through to the file it names.
pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let target = match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => fs::canonicalize(path)?,
        _ => path.to_owned(),
    };
    let dir = target.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mode = fs::metadata(&target)
        .map(|m| m.permissions().mode() & 0o7777)
        .unwrap_or(0o644);
    let name = target.file_name().and_then(|n| n.to_str()).unwrap_or("settings.toml");
    let mut n = 0u32;
    let (tmp, mut file) = loop {
        let tmp = dir.join(format!(".{name}.{}.{n}", std::process::id()));
        match fs::OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(f) => break (tmp, f),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && n < 100 => n += 1,
            Err(e) => return Err(e),
        }
    };
    let result = (|| {
        file.write_all(text.as_bytes())?;
        file.set_permissions(fs::Permissions::from_mode(mode))?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, &target)?;
        if let Ok(d) = fs::File::open(dir) {
            let _ = d.sync_all();
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// All four files of a directory.
#[derive(Debug, Clone)]
pub struct Store {
    pub dir: PathBuf,
    pub docs: Vec<Doc>,
    /// Changes written, the last one last.
    pub undo: Vec<Change>,
}

impl Store {
    pub fn open(dir: &Path) -> Store {
        Store {
            dir: dir.to_owned(),
            docs: Kind::ALL.iter().map(|k| Doc::new(*k, dir)).collect(),
            undo: Vec::new(),
        }
    }

    pub fn doc(&self, kind: Kind) -> &Doc {
        &self.docs[kind as usize]
    }

    pub fn doc_mut(&mut self, kind: Kind) -> &mut Doc {
        &mut self.docs[kind as usize]
    }

    /// Why nothing can be written in the directory, if it cannot (a
    /// read-only folder, or one that cannot be made): the file is written
    /// as a new file beside the old one and renamed over it, so the folder
    /// is what must be writable.
    pub fn read_only(&self) -> Option<String> {
        let mut at = self.dir.as_path();
        // The folder, or the nearest one above it that is there to make it in.
        while !at.exists() {
            at = at.parent()?;
        }
        let c = std::ffi::CString::new(at.as_os_str().as_encoded_bytes()).ok()?;
        // SAFETY: a NUL-terminated path.
        if unsafe { libc::access(c.as_ptr(), libc::W_OK) } == 0 {
            return None;
        }
        let e = io::Error::last_os_error();
        Some(if at == self.dir {
            format!("{} cannot be written: {e}", at.display())
        } else {
            format!("{} cannot be made in {}: {e}", self.dir.display(), at.display())
        })
    }

    /// Whether none of the files exists yet (the first start).
    pub fn first_run(&self) -> bool {
        self.docs.iter().all(|d| !d.exists())
    }

    /// Applies, validates, writes, and remembers the change for undo.
    pub fn apply(&mut self, kind: Kind, op: &Op, what: &str) -> Result<(), Refused> {
        let change = self.doc_mut(kind).apply(op, what)?;
        if change.before.as_deref() != Some(change.after.as_str()) {
            self.undo.push(change);
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
        Ok(())
    }

    /// Undoes the last change. Returns what it was.
    pub fn undo_last(&mut self) -> Option<Result<String, Refused>> {
        let change = self.undo.pop()?;
        Some(self.doc_mut(change.kind).undo(&change).map(|()| change.what.clone()))
    }

    /// Reads every file again; the kinds whose text changed.
    pub fn reload(&mut self) -> Vec<Kind> {
        let mut out = Vec::new();
        for d in &mut self.docs {
            if d.reload() {
                out.push(d.kind);
            }
        }
        out
    }
}
