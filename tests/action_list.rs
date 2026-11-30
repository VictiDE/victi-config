//! The list of action names in the comment of the default `metator.toml` is
//! every action the schema takes, no more: metator's tests read it as
//! victi-config's list of actions (`tests/model/bindings.rs`), so a branch
//! that adds an action must add it there too.

use std::collections::BTreeSet;
use std::path::Path;

use victi_config::{MetatorConfig, load_str};

fn comment_list() -> BTreeSet<String> {
    let text = include_str!("../defaults/metator.toml");
    let mut listed = BTreeSet::new();
    let mut inside = false;
    for line in text.lines() {
        let Some(rest) = line.strip_prefix('#') else {
            inside = false;
            continue;
        };
        let rest = rest.trim();
        if let Some(list) = rest.strip_prefix("action:")
            && listed.is_empty()
        {
            inside = true;
            listed.extend(
                list.split(',')
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(String::from),
            );
        } else if inside && !rest.contains(':') {
            listed.extend(
                rest.split(',')
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(String::from),
            );
        } else {
            inside = false;
        }
    }
    listed
}

/// The names the schema takes, as its error for an unknown one lists them.
fn schema_list() -> BTreeSet<String> {
    let e = load_str::<MetatorConfig>(
        Path::new("metator.toml"),
        "[[bindings]]\nchord = \"Super+A\"\naction = \"no-such-action\"\n",
    )
    .expect_err("an unknown action");
    let text = e.message;
    let list = text.split("expected one of").nth(1).expect("the list of names");
    list.split('`').skip(1).step_by(2).map(String::from).collect()
}

#[test]
fn the_defaults_comment_lists_every_action() {
    let comment = comment_list();
    let schema = schema_list();
    assert!(schema.len() > 100, "{schema:?}");
    let missing: Vec<_> = schema.difference(&comment).collect();
    let extra: Vec<_> = comment.difference(&schema).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "not in the comment: {missing:?}; not actions: {extra:?}"
    );
}
