//! Edits of a `toml_edit` document that keep what the person wrote: the
//! comments, the order of keys and tables, blank lines, dotted keys and
//! inline tables, the decoration of a value that is replaced.
//!
//! An edit is an [`Op`], never a text: the store applies it to a copy of the
//! document, validates the result with victi-config and only then writes it.

use std::fmt;

use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, TableLike, Value};

/// One step of a key path: a key, or an entry of an array of tables.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Seg {
    Key(String),
    Index(usize),
}

/// A key path such as `input.keyboard.layout` or `output[1].scale`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct KeyPath(pub Vec<Seg>);

impl KeyPath {
    /// Parses `a.b[2].c`. Keys are bare words (letters, digits, `_`, `-`).
    pub fn parse(s: &str) -> KeyPath {
        let mut out = Vec::new();
        for part in s.split('.').filter(|p| !p.is_empty()) {
            let (key, rest) = match part.find('[') {
                Some(i) => (&part[..i], &part[i..]),
                None => (part, ""),
            };
            if !key.is_empty() {
                out.push(Seg::Key(key.to_owned()));
            }
            for idx in rest.split('[').filter(|x| !x.is_empty()) {
                if let Ok(n) = idx.trim_end_matches(']').parse() {
                    out.push(Seg::Index(n));
                }
            }
        }
        KeyPath(out)
    }

    pub fn key(&self) -> Option<&str> {
        match self.0.last() {
            Some(Seg::Key(k)) => Some(k),
            _ => None,
        }
    }

    pub fn parent(&self) -> KeyPath {
        KeyPath(self.0[..self.0.len().saturating_sub(1)].to_vec())
    }

    pub fn join(&self, key: &str) -> KeyPath {
        let mut v = self.0.clone();
        v.push(Seg::Key(key.to_owned()));
        KeyPath(v)
    }

    pub fn index(&self, i: usize) -> KeyPath {
        let mut v = self.0.clone();
        v.push(Seg::Index(i));
        KeyPath(v)
    }
}

impl fmt::Display for KeyPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for s in &self.0 {
            match s {
                Seg::Key(k) => {
                    if !first {
                        f.write_str(".")?;
                    }
                    f.write_str(k)?;
                }
                Seg::Index(i) => write!(f, "[{i}]")?,
            }
            first = false;
        }
        Ok(())
    }
}

/// What can be done to a document.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// Set the value at the path, making the tables on the way.
    Set(KeyPath, toml::Value),
    /// Remove the key (its default then applies). Nothing if it is not there.
    Remove(KeyPath),
    /// Append an entry to the array of tables at the path (`[[bindings]]`),
    /// with these keys in this order, and an optional comment line above it.
    Push(KeyPath, Vec<(String, toml::Value)>, Option<String>),
    /// Remove entry `i` of the array of tables at the path.
    RemoveEntry(KeyPath, usize),
    /// Move entry `from` of the array of tables at the path to place `to`.
    MoveEntry(KeyPath, usize, usize),
    /// Append a value to the array at the path (`pinned = ["foot"]`), the
    /// key made if it is not there. The array keeps its layout: one value a
    /// line stays so, and every comment in it stays.
    Append(KeyPath, toml::Value),
    /// Remove item `i` of the array at the path; a comment line above it
    /// goes to what follows.
    RemoveItem(KeyPath, usize),
    /// Move item `from` of the array at the path to place `to`; the places
    /// keep their spacing and comments, the values move.
    MoveItem(KeyPath, usize, usize),
    /// Several, in order, as one change.
    Many(Vec<Op>),
}

/// Why an operation could not be applied to the document (before
/// validation, which is victi-config's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditError(pub String);

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A `toml::Value` as a `toml_edit::Value` with the plain formatting.
pub fn to_edit(v: &toml::Value) -> Value {
    match v {
        toml::Value::String(s) => Value::from(s.as_str()),
        toml::Value::Integer(i) => Value::from(*i),
        toml::Value::Float(f) => Value::from(*f),
        toml::Value::Boolean(b) => Value::from(*b),
        toml::Value::Datetime(d) => d.to_string().parse().unwrap_or_else(|_| Value::from(d.to_string())),
        toml::Value::Array(a) => {
            let mut arr = toml_edit::Array::new();
            for x in a {
                arr.push(to_edit(x));
            }
            Value::Array(arr)
        }
        toml::Value::Table(t) => {
            let mut it = toml_edit::InlineTable::new();
            for (k, x) in t {
                it.insert(k, to_edit(x));
            }
            Value::InlineTable(it)
        }
    }
}

/// Applies `op` to `doc`.
pub fn apply(doc: &mut DocumentMut, op: &Op) -> Result<(), EditError> {
    match op {
        Op::Set(path, value) => set(doc, path, value),
        Op::Remove(path) => remove(doc, path),
        Op::Push(path, keys, comment) => push(doc, path, keys, comment.as_deref()),
        Op::RemoveEntry(path, i) => remove_entry(doc, path, *i),
        Op::MoveEntry(path, from, to) => move_entry(doc, path, *from, *to),
        Op::Append(path, value) => append(doc, path, value),
        Op::RemoveItem(path, i) => remove_item(doc, path, *i),
        Op::MoveItem(path, from, to) => move_item(doc, path, *from, *to),
        Op::Many(ops) => ops.iter().try_for_each(|o| apply(doc, o)),
    }
}

/// The table-like thing at `path` (a table, an inline table, an entry of an
/// array of tables), made on the way if `make`.
fn table_at<'a>(
    doc: &'a mut DocumentMut,
    path: &[Seg],
    make: bool,
) -> Result<Option<&'a mut dyn TableLike>, EditError> {
    let mut cur: &mut dyn TableLike = doc.as_table_mut();
    let mut i = 0;
    while i < path.len() {
        let Seg::Key(key) = &path[i] else {
            return Err(EditError(format!(
                "a list index where a key was expected in {}",
                KeyPath(path.to_vec())
            )));
        };
        if cur.get(key).is_none() {
            if !make {
                return Ok(None);
            }
            let mut t = Table::new();
            // A table on the way to another one ([input.keyboard]) is not
            // written as a header of its own.
            t.set_implicit(true);
            cur.insert(key, Item::Table(t));
        }
        let item = cur.get_mut(key).expect("present");
        match item {
            Item::ArrayOfTables(aot) => {
                let Some(Seg::Index(n)) = path.get(i + 1) else {
                    return Err(EditError(format!("{key} is a list of tables; an index is needed")));
                };
                let len = aot.len();
                cur = aot
                    .get_mut(*n)
                    .ok_or_else(|| EditError(format!("{key} has {len} entries, not {}", n + 1)))?;
                i += 2;
            }
            other => {
                cur = other
                    .as_table_like_mut()
                    .ok_or_else(|| EditError(format!("{key} is a value, not a table")))?;
                i += 1;
            }
        }
    }
    Ok(Some(cur))
}

fn set(doc: &mut DocumentMut, path: &KeyPath, value: &toml::Value) -> Result<(), EditError> {
    let key = path
        .key()
        .ok_or_else(|| EditError(format!("{path} does not end in a key")))?;
    let parent = path.parent();
    let table = table_at(doc, &parent.0, true)?.expect("made");
    let mut new = to_edit(value);
    let inserted = match table.get_mut(key) {
        Some(Item::Value(old)) => {
            // Keep the spaces and the comment round the old value.
            *new.decor_mut() = old.decor().clone();
            *old = new;
            false
        }
        Some(item @ Item::None) => {
            *item = Item::Value(new);
            true
        }
        Some(_) => return Err(EditError(format!("{path} is a table, not a value"))),
        None => {
            table.insert(key, Item::Value(new));
            true
        }
    };
    if inserted {
        // A table made on the way is implicit; once it holds a key of its
        // own it needs its header.
        if let Some(t) = concrete_table(doc, &parent.0)
            && t.is_implicit()
            && !t.is_dotted()
        {
            t.set_implicit(false);
        }
    }
    Ok(())
}

/// The `Table` at `path` (keys and entries of arrays of tables), if it is
/// one: `None` for an inline table or a path the document does not have.
fn concrete_table<'a>(doc: &'a mut DocumentMut, path: &[Seg]) -> Option<&'a mut Table> {
    let mut cur: &mut Table = doc.as_table_mut();
    let mut i = 0;
    while i < path.len() {
        let Seg::Key(key) = &path[i] else { return None };
        match cur.get_mut(key)? {
            Item::Table(t) => {
                cur = t;
                i += 1;
            }
            Item::ArrayOfTables(a) => {
                let Some(Seg::Index(n)) = path.get(i + 1) else {
                    return None;
                };
                cur = a.get_mut(*n)?;
                i += 2;
            }
            _ => return None,
        }
    }
    Some(cur)
}

/// Every `Table` of the document with its position and path, in no order.
fn all_tables(doc: &DocumentMut) -> Vec<(isize, Vec<Seg>)> {
    fn walk(t: &Table, path: &mut Vec<Seg>, out: &mut Vec<(isize, Vec<Seg>)>) {
        for (k, item) in t.iter() {
            match item {
                Item::Table(child) => {
                    path.push(Seg::Key(k.to_owned()));
                    if let Some(p) = child.position() {
                        out.push((p, path.clone()));
                    }
                    walk(child, path, out);
                    path.pop();
                }
                Item::ArrayOfTables(a) => {
                    for (n, child) in a.iter().enumerate() {
                        path.push(Seg::Key(k.to_owned()));
                        path.push(Seg::Index(n));
                        if let Some(p) = child.position() {
                            out.push((p, path.clone()));
                        }
                        walk(child, path, out);
                        path.pop();
                        path.pop();
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(doc.as_table(), &mut Vec::new(), &mut out);
    out
}

fn remove(doc: &mut DocumentMut, path: &KeyPath) -> Result<(), EditError> {
    let Some(key) = path.key() else {
        return Err(EditError(format!("{path} does not end in a key")));
    };
    let parent = path.parent();
    let Some(table) = table_at(doc, &parent.0, false)? else {
        return Ok(());
    };
    let keys: Vec<String> = table.iter().map(|(k, _)| k.to_owned()).collect();
    let Some(at) = keys.iter().position(|k| k == key) else {
        return Ok(());
    };
    // The comment lines above the key stay where they are: they go to the
    // key that follows, or above the table that follows.
    let prefix = table
        .key(key)
        .and_then(|k| k.leaf_decor().prefix())
        .and_then(|p| p.as_str())
        .map(str::to_owned)
        .unwrap_or_default();
    let is_value = matches!(table.get(key), Some(Item::Value(_)));
    table.remove(key);
    let comments = keep_comments(&prefix);
    if is_value && !comments.is_empty() {
        let next_value = keys[at + 1..]
            .iter()
            .find(|k| matches!(table.get(k), Some(Item::Value(_))))
            .cloned();
        if let Some(next) = next_value {
            if let Some(mut k) = table.key_mut(&next) {
                let old = k
                    .leaf_decor()
                    .prefix()
                    .and_then(|p| p.as_str())
                    .unwrap_or("")
                    .to_owned();
                k.leaf_decor_mut().set_prefix(format!("{comments}{old}"));
            }
        } else {
            let here = concrete_table(doc, &parent.0).and_then(|t| t.position());
            let following = here.and_then(|h| {
                all_tables(doc)
                    .into_iter()
                    .filter(|(p, _)| *p > h)
                    .min_by_key(|(p, _)| *p)
                    .map(|(_, path)| path)
            });
            match following.and_then(|p| concrete_table(doc, &p)) {
                Some(t) => {
                    let old = t.decor().prefix().and_then(|p| p.as_str()).unwrap_or("").to_owned();
                    let lead = if old.starts_with('\n') { "\n" } else { "" };
                    t.decor_mut()
                        .set_prefix(format!("{lead}{comments}{}", old.trim_start_matches('\n')));
                }
                None => {
                    let old = doc.trailing().as_str().unwrap_or("").to_owned();
                    doc.set_trailing(format!("{comments}{old}"));
                }
            }
        }
    }
    // An implicit table that is left empty disappears with its last key.
    prune(doc, &parent);
    Ok(())
}

/// The comment lines of a decoration prefix (with their newlines), without
/// the blank lines and spaces round them.
fn keep_comments(prefix: &str) -> String {
    let mut out = String::new();
    for line in prefix.split_inclusive('\n') {
        if line.trim_start().starts_with('#') {
            out.push_str(line.trim_start());
            if !line.ends_with('\n') {
                out.push('\n');
            }
        } else if line.trim().is_empty() && !out.is_empty() {
            out.push('\n');
        }
    }
    out
}

/// Removes empty implicit tables along `path`, deepest first.
fn prune(doc: &mut DocumentMut, path: &KeyPath) {
    let mut p = path.clone();
    while let Some(key) = p.key().map(str::to_owned) {
        let parent = p.parent();
        let Ok(Some(t)) = table_at(doc, &parent.0, false) else {
            return;
        };
        let empty_implicit = match t.get(&key) {
            Some(Item::Table(child)) => child.is_empty() && child.is_implicit(),
            _ => false,
        };
        if empty_implicit {
            t.remove(&key);
        } else {
            return;
        }
        p = parent;
    }
}

fn aot_at<'a>(
    doc: &'a mut DocumentMut,
    path: &KeyPath,
    make: bool,
) -> Result<Option<&'a mut ArrayOfTables>, EditError> {
    let key = path
        .key()
        .ok_or_else(|| EditError(format!("{path} does not end in a key")))?;
    let parent = path.parent();
    let Some(table) = table_at(doc, &parent.0, make)? else {
        return Ok(None);
    };
    // An empty list written `key = []` (a list with defaults emptied)
    // becomes the array of tables an entry goes into.
    let empty_inline = matches!(table.get(key), Some(Item::Value(toml_edit::Value::Array(a))) if a.is_empty());
    if table.get(key).is_none() || (make && empty_inline) {
        if !make {
            return Ok(None);
        }
        table.insert(key, Item::ArrayOfTables(ArrayOfTables::new()));
    }
    match table.get_mut(key) {
        Some(Item::ArrayOfTables(a)) => Ok(Some(a)),
        _ => Err(EditError(format!("{path} is not a list of tables ([[{path}]])"))),
    }
}

fn push(
    doc: &mut DocumentMut,
    path: &KeyPath,
    keys: &[(String, toml::Value)],
    comment: Option<&str>,
) -> Result<(), EditError> {
    let aot = aot_at(doc, path, true)?.expect("made");
    let mut t = Table::new();
    for (k, v) in keys {
        t.insert(k, Item::Value(to_edit(v)));
    }
    let prefix = match comment {
        Some(c) => format!("\n# {c}\n"),
        None => "\n".to_owned(),
    };
    t.decor_mut().set_prefix(prefix);
    aot.push(t);
    Ok(())
}

fn remove_entry(doc: &mut DocumentMut, path: &KeyPath, i: usize) -> Result<(), EditError> {
    let Some(aot) = aot_at(doc, path, false)? else {
        return Err(EditError(format!("there is no [[{path}]]")));
    };
    if i >= aot.len() {
        return Err(EditError(format!(
            "[[{path}]] has {} entries, not {}",
            aot.len(),
            i + 1
        )));
    }
    let prefix = aot
        .get(i)
        .and_then(|t| t.decor().prefix())
        .and_then(|p| p.as_str())
        .unwrap_or("")
        .to_owned();
    aot.remove(i);
    // The comment above a removed entry introduces what follows it.
    let comments = keep_comments(&prefix);
    if !comments.is_empty()
        && let Some(next) = aot.get_mut(i)
    {
        let old = next.decor().prefix().and_then(|p| p.as_str()).unwrap_or("").to_owned();
        let old_comments = keep_comments(&old);
        next.decor_mut().set_prefix(format!("\n{comments}{old_comments}"));
    }
    Ok(())
}

fn move_entry(doc: &mut DocumentMut, path: &KeyPath, from: usize, to: usize) -> Result<(), EditError> {
    let Some(aot) = aot_at(doc, path, false)? else {
        return Err(EditError(format!("there is no [[{path}]]")));
    };
    let n = aot.len();
    if from >= n || to >= n {
        return Err(EditError(format!("[[{path}]] has {n} entries")));
    }
    if from == to {
        return Ok(());
    }
    // Rebuild the list in the new order; each table keeps its own decoration.
    let mut tables: Vec<Table> = aot.iter().cloned().collect();
    let t = tables.remove(from);
    tables.insert(to, t);
    // Tables are written at their position: keep the positions in place
    // so the list stays where it was in the file.
    let positions: Vec<Option<isize>> = aot.iter().map(|t| t.position()).collect();
    aot.clear();
    for (mut t, pos) in tables.into_iter().zip(positions) {
        t.set_position(pos);
        aot.push(t);
    }
    Ok(())
}

/// The array value at `path`, if the document has one there.
fn array_at<'a>(doc: &'a mut DocumentMut, path: &KeyPath) -> Result<Option<&'a mut Array>, EditError> {
    let key = path
        .key()
        .ok_or_else(|| EditError(format!("{path} does not end in a key")))?;
    let Some(table) = table_at(doc, &path.parent().0, false)? else {
        return Ok(None);
    };
    match table.get_mut(key) {
        None | Some(Item::None) => Ok(None),
        Some(Item::Value(Value::Array(a))) => Ok(Some(a)),
        Some(_) => Err(EditError(format!("{path} is not a list"))),
    }
}

fn decor_str(d: Option<&toml_edit::RawString>) -> String {
    d.and_then(|r| r.as_str()).unwrap_or("").to_owned()
}

fn append(doc: &mut DocumentMut, path: &KeyPath, value: &toml::Value) -> Result<(), EditError> {
    let Some(arr) = array_at(doc, path)? else {
        return set(doc, path, &toml::Value::Array(vec![value.clone()]));
    };
    let mut new = to_edit(value);
    let n = arr.len();
    let last_prefix = arr.get(n.wrapping_sub(1)).map(|v| decor_str(v.decor().prefix()));
    match last_prefix {
        // One value a line: the new one on a line of its own, indented as
        // the last; what came after the last value (a comment before `]`)
        // stays after it, so it goes before the new one.
        Some(lp) if lp.contains('\n') => {
            let indent = lp.rsplit('\n').next().unwrap_or("").to_owned();
            let trailing = decor_str(Some(arr.trailing()));
            let (head, tail) = match trailing.rfind('\n') {
                Some(i) => (trailing[..=i].to_owned(), trailing[i + 1..].to_owned()),
                None => ("\n".to_owned(), trailing.clone()),
            };
            if let Some(last) = arr.get_mut(n - 1)
                && decor_str(last.decor().suffix()).trim().is_empty()
            {
                last.decor_mut().set_suffix("");
            }
            new.decor_mut().set_prefix(format!("{head}{indent}"));
            new.decor_mut().set_suffix("");
            arr.set_trailing(format!("\n{tail}"));
        }
        Some(_) => {
            new.decor_mut().set_prefix(" ");
            new.decor_mut().set_suffix("");
        }
        None => {
            new.decor_mut().set_prefix("");
            new.decor_mut().set_suffix("");
        }
    }
    arr.push_formatted(new);
    Ok(())
}

fn remove_item(doc: &mut DocumentMut, path: &KeyPath, i: usize) -> Result<(), EditError> {
    let Some(arr) = array_at(doc, path)? else {
        return Err(EditError(format!("there is no {path}")));
    };
    if i >= arr.len() {
        return Err(EditError(format!("{path} has {} items, not {}", arr.len(), i + 1)));
    }
    let prefix = decor_str(arr.get(i).and_then(|v| v.decor().prefix()));
    arr.remove(i);
    // The comments of the removed value's place (the line above it, and the
    // one after it, which the next place holds) introduce what follows it,
    // each on a line of its own at the list's indent.
    let merged = |next: &str| -> String {
        let after_nl = |d: &str| d.contains('\n').then(|| d.rsplit('\n').next().unwrap_or("").to_owned());
        let indent = after_nl(&prefix)
            .or_else(|| after_nl(next))
            .unwrap_or_else(|| "    ".to_owned());
        let lines: String = comment_lines(&prefix)
            .into_iter()
            .chain(comment_lines(next))
            .map(|c| format!("{indent}{c}\n"))
            .collect();
        format!("\n{lines}{indent}")
    };
    let has_comment = prefix.contains('#');
    match arr.get_mut(i) {
        Some(next) => {
            let old = decor_str(next.decor().prefix());
            if has_comment || (old.contains('#') && !old.starts_with('\n')) {
                next.decor_mut().set_prefix(merged(&old));
            } else if i == 0 {
                // The first now: no space after `[` that was not there.
                next.decor_mut().set_prefix(prefix);
            }
        }
        None => {
            let old = decor_str(Some(arr.trailing()));
            if has_comment || old.contains('#') {
                let tail = old.rsplit('\n').next().unwrap_or("").to_owned();
                let m = merged(&old);
                let body = m.rsplit_once('\n').map_or(m.clone(), |(b, _)| format!("{b}\n"));
                arr.set_trailing(format!("{body}{tail}"));
            }
            if arr.is_empty() {
                arr.set_trailing_comma(false);
            }
        }
    }
    Ok(())
}

/// The comments in a decoration, each without the spaces round it.
fn comment_lines(s: &str) -> Vec<String> {
    s.lines()
        .map(str::trim)
        .filter(|l| l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

fn move_item(doc: &mut DocumentMut, path: &KeyPath, from: usize, to: usize) -> Result<(), EditError> {
    let Some(arr) = array_at(doc, path)? else {
        return Err(EditError(format!("there is no {path}")));
    };
    let n = arr.len();
    if from >= n || to >= n {
        return Err(EditError(format!("{path} has {n} items")));
    }
    if from == to {
        return Ok(());
    }
    let multiline = arr.iter().any(|v| decor_str(v.decor().prefix()).contains('\n'))
        || decor_str(Some(arr.trailing())).contains('\n');
    if !multiline {
        // On one line: the values move, the spaces stay where they are.
        let decors: Vec<toml_edit::Decor> = arr.iter().map(|v| v.decor().clone()).collect();
        let mut values: Vec<Value> = arr.iter().cloned().collect();
        let v = values.remove(from);
        values.insert(to, v);
        for (k, (mut v, d)) in values.into_iter().zip(decors).enumerate() {
            *v.decor_mut() = d;
            arr.replace_formatted(k, v);
        }
        return Ok(());
    }
    // One value a line: a value's place before it holds the comment after the value before
    // it (up to the first line break) and then the lines above the value
    // itself. Each value moves with the lines above it and the comment after
    // it; the comment after `[` stays there.
    let split = |d: &str| -> (String, String) {
        if d.starts_with('\n') {
            return (String::new(), d.to_owned());
        }
        match d.find('\n') {
            Some(i) => (d[..i].to_owned(), d[i..].to_owned()),
            None => (d.to_owned(), String::new()),
        }
    };
    let parts: Vec<(String, String)> = arr.iter().map(|v| split(&decor_str(v.decor().prefix()))).collect();
    let (end_trail, end_rest) = split(&decor_str(Some(arr.trailing())));
    let bracket = parts[0].0.clone();
    // (value, lines above it, comment after it)
    let mut items: Vec<(Value, String, String)> = arr
        .iter()
        .enumerate()
        .map(|(k, v)| {
            let after = parts.get(k + 1).map_or(end_trail.clone(), |p| p.0.clone());
            (v.clone(), parts[k].1.clone(), after)
        })
        .collect();
    let item = items.remove(from);
    items.insert(to, item);
    let mut before = bracket;
    for (k, (mut v, above, after)) in items.into_iter().enumerate() {
        v.decor_mut().set_prefix(format!("{before}{above}"));
        arr.replace_formatted(k, v);
        before = after;
    }
    arr.set_trailing(format!("{before}{end_rest}"));
    Ok(())
}

/// The item at `path`, if the document has it.
pub fn get<'a>(doc: &'a DocumentMut, path: &KeyPath) -> Option<&'a Item> {
    let mut item: &Item = doc.as_item();
    let mut i = 0;
    while i < path.0.len() {
        match (&path.0[i], item) {
            (Seg::Key(k), it) => {
                item = it.as_table_like()?.get(k)?;
            }
            (Seg::Index(n), Item::ArrayOfTables(a)) => {
                let t = a.get(*n)?;
                // An entry is a table; descend into it by its keys.
                if i + 1 == path.0.len() {
                    return None;
                }
                let Seg::Key(k) = &path.0[i + 1] else { return None };
                item = t.get(k)?;
                i += 1;
            }
            (Seg::Index(n), Item::Value(Value::Array(a))) => {
                let _ = a.get(*n)?;
                return None;
            }
            _ => return None,
        }
        i += 1;
    }
    Some(item)
}

/// Whether the document sets the key at `path`.
pub fn has(doc: &DocumentMut, path: &KeyPath) -> bool {
    get(doc, path).is_some_and(|i| !i.is_none())
}

/// Whether the list at `path` (an array of tables, or an array of values)
/// carries a comment among or inside its entries, other than a line that
/// starts with `ours`. A comment after an array on its key's line is one
/// of them; one above the key is not: removing the key leaves it in the
/// file.
pub fn has_comments(doc: &DocumentMut, path: &KeyPath, ours: &str) -> bool {
    fn raw(out: &mut String, s: Option<&toml_edit::RawString>) {
        if let Some(s) = s.and_then(|s| s.as_str()) {
            out.push_str(s);
            out.push('\n');
        }
    }
    fn value(out: &mut String, v: &Value) {
        raw(out, v.decor().prefix());
        raw(out, v.decor().suffix());
        match v {
            Value::Array(a) => {
                raw(out, Some(a.trailing()));
                a.iter().for_each(|v| value(out, v));
            }
            Value::InlineTable(t) => t.iter().for_each(|(_, v)| value(out, v)),
            _ => {}
        }
    }
    fn table(out: &mut String, t: &Table) {
        raw(out, t.decor().prefix());
        raw(out, t.decor().suffix());
        for (k, item) in t.iter() {
            if let Some(key) = t.key(k) {
                raw(out, key.leaf_decor().prefix());
                raw(out, key.leaf_decor().suffix());
            }
            match item {
                Item::Value(v) => value(out, v),
                Item::Table(t) => table(out, t),
                Item::ArrayOfTables(a) => a.iter().for_each(|t| table(out, t)),
                Item::None => {}
            }
        }
    }
    let mut decor = String::new();
    match get(doc, path) {
        Some(Item::ArrayOfTables(a)) => a.iter().for_each(|t| table(&mut decor, t)),
        // A comment after the value, on the key's line, goes with the key.
        Some(Item::Value(v)) => value(&mut decor, v),
        _ => {}
    }
    decor
        .lines()
        .map(str::trim_start)
        .any(|l| l.starts_with('#') && !l.starts_with(ours))
}
