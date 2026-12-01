//! An entry's `Exec=` as the words to run, as the Desktop Entry
//! Specification reads it: words split on spaces, `"…"` quoting with `\"`,
//! `` \` ``, `\$` and `\\` inside it, and the field codes replaced: `%f`
//! `%u` by the first file or URL, `%F` `%U` by all of them, `%i` by
//! `--icon ICON`, `%c` by the name, `%k` by the entry's path, `%%` by `%`;
//! the deprecated ones dropped. No shell is ever involved.

use std::path::Path;

use super::Entry;

/// The words of an `Exec` value (field codes left as they are).
pub fn words(exec: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut started = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                started = true;
                loop {
                    match chars.next() {
                        None => return Err(format!("an unclosed quote in '{exec}'")),
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(e @ ('"' | '`' | '$' | '\\')) => cur.push(e),
                            Some(o) => {
                                cur.push('\\');
                                cur.push(o);
                            }
                            None => return Err(format!("an unclosed quote in '{exec}'")),
                        },
                        Some(o) => cur.push(o),
                    }
                }
            }
            ' ' | '\t' | '\n' => {
                if started {
                    out.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            o => {
                started = true;
                cur.push(o);
            }
        }
    }
    if started {
        out.push(cur);
    }
    if out.is_empty() {
        return Err("nothing to run".into());
    }
    Ok(out)
}

/// The words that run `exec` (an entry's own or one of its actions'), with
/// these files or URLs. An `Exec` without a code for them gets them at the
/// end, as `xdg-open` does.
pub fn expand(entry: &Entry, exec: &str, targets: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut took = false;
    for w in words(exec)? {
        match w.as_str() {
            "%F" | "%U" => {
                out.extend(targets.iter().cloned());
                took = true;
            }
            "%f" | "%u" => {
                out.extend(targets.first().cloned());
                took = true;
            }
            "%i" => {
                if !entry.icon.is_empty() {
                    out.push("--icon".into());
                    out.push(entry.icon.clone());
                }
            }
            "%d" | "%D" | "%n" | "%N" | "%v" | "%m" => {}
            _ => {
                let mut s = String::new();
                let mut chars = w.chars();
                while let Some(c) = chars.next() {
                    if c != '%' {
                        s.push(c);
                        continue;
                    }
                    match chars.next() {
                        Some('%') => s.push('%'),
                        Some('f' | 'u') => {
                            s.push_str(targets.first().map_or("", String::as_str));
                            took = true;
                        }
                        Some('c') => s.push_str(&entry.name),
                        Some('k') => s.push_str(&entry.path.display().to_string()),
                        _ => {}
                    }
                }
                out.push(s);
            }
        }
    }
    if !took {
        out.extend(targets.iter().cloned());
    }
    if out.is_empty() {
        return Err("nothing to run".into());
    }
    Ok(out)
}

/// The type of a file by its name, for the few kinds VictiDE opens itself
/// (a screenshot, a settings file, a folder); `None` for any other, which
/// is left to `xdg-open`.
pub fn guess_type(path: &Path) -> Option<&'static str> {
    if path.is_dir() {
        return Some("inode/directory");
    }
    let ext = path.extension()?.to_str()?.to_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "txt" | "log" | "conf" | "list" => "text/plain",
        "toml" => "application/toml",
        "html" | "htm" => "text/html",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" => "audio/ogg",
        "flac" => "audio/flac",
        "zip" => "application/zip",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(exec: &str) -> Entry {
        Entry {
            id: "x.desktop".into(),
            name: "Viewer".into(),
            icon: "viewer".into(),
            path: "/usr/share/applications/x.desktop".into(),
            exec: exec.into(),
            ..Entry::default()
        }
    }

    fn run(exec: &str, targets: &[&str]) -> Vec<String> {
        let t: Vec<String> = targets.iter().map(|s| (*s).to_owned()).collect();
        expand(&entry(exec), exec, &t).unwrap()
    }

    #[test]
    fn an_exec_line_is_read_as_the_specification_says() {
        assert_eq!(run("eog %U", &["/a.png", "/b.png"]), ["eog", "/a.png", "/b.png"]);
        assert_eq!(run("eog %u", &["/a.png", "/b.png"]), ["eog", "/a.png"]);
        assert_eq!(run("firefox %u", &[]), ["firefox"]);
        assert_eq!(
            run("app --file=%f %i %c", &["/a"]),
            ["app", "--file=/a", "--icon", "viewer", "Viewer"]
        );
        assert_eq!(
            run("app %k 100%%", &[]),
            ["app", "/usr/share/applications/x.desktop", "100%"]
        );
        assert_eq!(
            run("\"/opt/my app/run\" \"a \\\"b\\\" \\$c\"", &[]),
            ["/opt/my app/run", "a \"b\" $c"]
        );
        assert_eq!(
            run("mpv --player-operation-mode=pseudo-gui --", &["/v.mp4"]),
            ["mpv", "--player-operation-mode=pseudo-gui", "--", "/v.mp4"]
        );
        assert_eq!(
            run("viewer", &["/a.png"]),
            ["viewer", "/a.png"],
            "no code: added at the end"
        );
        assert_eq!(run("viewer %d %m", &[]), ["viewer"]);
        assert!(words("x \"open").is_err());
        assert!(words("   ").is_err());
        assert_eq!(words("a \"\" b").unwrap(), ["a", "", "b"]);
    }

    #[test]
    fn a_files_type_is_guessed_from_its_name() {
        assert_eq!(guess_type(Path::new("/tmp/Screenshot.PNG")), Some("image/png"));
        assert_eq!(guess_type(Path::new("/c/victi/shell.toml")), Some("application/toml"));
        assert_eq!(guess_type(Path::new("/")), Some("inode/directory"));
        assert_eq!(guess_type(Path::new("/x/file.unknown")), None);
    }
}
