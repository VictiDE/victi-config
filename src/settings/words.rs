//! A list of words (a command) typed as one line, and back: how a
//! settings field shows `["foot", "-e", "htop"]` and reads it again.

/// Splits a command line into words: spaces separate, double or single
/// quotes group, a backslash takes the next character as it is.
pub fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut any = false;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (_, '\\') => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                    any = true;
                }
            }
            (None, '"' | '\'') => {
                quote = Some(c);
                any = true;
            }
            (Some(q), c) if c == q => quote = None,
            (None, c) if c.is_whitespace() => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            (_, c) => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

/// Words as one line that [`words`] reads back the same.
pub fn join_words(w: &[String]) -> String {
    w.iter()
        .map(|x| {
            if x.is_empty() || x.chars().any(|c| c.is_whitespace() || "\"'\\".contains(c)) {
                format!("\"{}\"", x.replace('\\', "\\\\").replace('"', "\\\""))
            } else {
                x.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
