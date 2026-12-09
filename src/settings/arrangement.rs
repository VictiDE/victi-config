//! The arrangement of the applied look's places as rows of the settings
//! interface (Appearance, "Arrange"; `crate::arrange`): one `list` row per
//! place, `arrange:PLACE`, its items the ones shown there in order, and
//! `arrange:hidden`, what is not shown. What the person changes is written
//! to `[look.arrangement.ID]` of victi.toml.
//!
//! * `add arrange:PLACE ITEM [AT]`: the item shown there (at AT, from 0;
//!   else last), from wherever it was;
//! * `add arrange:hidden ITEM`, `remove arrange:PLACE N`: not shown;
//! * `move arrange:PLACE FROM TO`: along the place;
//! * `reset arrange:PLACE`: the place as the look has it; `reset arrange`:
//!   the whole arrangement.
//!
//! Only while the caller knows the look's places ([`Context::arrange`]):
//! the shell, for a look that is not a shell look.

use toml::Value;

use super::catalog::Page;
use super::edit::{KeyPath, Op};
use super::iface::{Choice, Context, Item, Row, file_of, refused};
use super::store::{Kind, Parsed, Store};
use crate::arrange::{self, Arrangement, By, Resolved};

/// What the caller knows of the look's places.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArrangeContext {
    /// The look applied (its id: the arrangement's table in victi.toml).
    pub look: String,
    /// Its name, as said.
    pub name: String,
    /// The places and items in effect.
    pub table: arrange::Table,
    /// The look's own default arrangement (a derived look's).
    pub look_default: Option<Arrangement>,
    /// The plugins' changes, in the order they were enabled.
    pub layers: Vec<arrange::Layer>,
    pub live: arrange::Live,
}

impl ArrangeContext {
    /// Worked out with the person's arrangement as `store` has it.
    pub fn resolve(&self, store: &Store) -> Resolved {
        let (person, notes) = person(store, &self.look);
        let mut r = arrange::resolve(
            &self.table,
            self.look_default.as_ref(),
            &self.layers,
            &person,
            &self.live,
        );
        r.notes.splice(0..0, notes);
        r
    }
}

/// Whether a row id is an arrangement's.
pub fn is_arrange(id: &str) -> bool {
    id == "arrange" || id.starts_with("arrange:")
}

/// The person's arrangement of a look, as victi.toml has it.
pub fn person(store: &Store, look: &str) -> (Arrangement, Vec<String>) {
    match &store.doc(Kind::Victi).value {
        Parsed::Victi(v) => v
            .look
            .arrangement
            .get(look)
            .map(Arrangement::from_table)
            .unwrap_or_default(),
        _ => Default::default(),
    }
}

fn key(look: &str) -> KeyPath {
    KeyPath::parse("look.arrangement").join(look)
}

pub fn by_words(by: &By, ctx: &ArrangeContext) -> String {
    match by {
        By::Look => String::new(),
        By::Person => "Placed by you".into(),
        By::Plugin(id) => {
            let name = ctx
                .layers
                .iter()
                .find(|l| l.plugin == *id)
                .map_or(id.as_str(), |l| l.name.as_str());
            format!("Moved by {name}")
        }
    }
}

/// The items that could go in `place` and are not there: those not shown,
/// those of other places that may move, a spacer and a separator more.
pub fn addable(ctx: &ArrangeContext, r: &Resolved, place: &arrange::PlaceDef) -> Vec<Choice> {
    let here = r.shown(&place.id);
    let mut out = Vec::new();
    let mut offer = |item: &str| {
        if here.contains(&item) || out.iter().any(|c: &Choice| c.value == item) {
            return;
        }
        if let Some(k) = arrange::known(&ctx.table, &ctx.live, item)
            && place.takes.contains(&k.kind)
            && (k.moves || r.find(item).is_none_or(|(p, _)| p == place.id))
            && (k.hide || r.find(item).is_some())
        {
            out.push(Choice {
                value: item.to_owned(),
                label: k.label,
            });
        }
    };
    for h in &r.hidden {
        offer(&h.item);
    }
    for (_, l) in &r.places {
        for x in l {
            offer(&x.item);
        }
    }
    for (id, _) in &ctx.live.plugins {
        offer(&format!("plugin:{id}"));
    }
    for (kind, prefix) in [("spacer", "spacer"), ("separator", "separator")] {
        if place.takes.iter().any(|t| t == kind) {
            let used = |n: usize| r.find(&format!("{prefix}:{n}")).is_some();
            if let Some(n) = (1..=arrange::MAX_SPACERS).find(|n| !used(*n)) {
                offer(&format!("{prefix}:{n}"));
            }
        }
    }
    out
}

/// The rows: one per place, then what is not shown, then what was left out.
pub fn rows(store: &Store, ctx: &Context) -> Vec<Row> {
    let Some(a) = &ctx.arrange else {
        return Vec::new();
    };
    let r = a.resolve(store);
    let (mine, _) = person(store, &a.look);
    let doc = store.doc(Kind::Victi);
    let mut out = Vec::new();
    for p in &a.table.places {
        let label = if p.group.is_empty() || p.group == p.label {
            p.label.clone()
        } else {
            format!("{}: {}", p.group, p.label)
        };
        let mut row = Row::new(format!("arrange:{}", p.id), Page::Appearance, "Arrange", "list", label);
        row.help = format!("What {} shows here, in order", a.name);
        row.file = file_of(Kind::Victi);
        row.key = format!("look.arrangement.{}.{}", a.look, p.id);
        row.ordered = true;
        let shown = r
            .places
            .iter()
            .find(|(id, _)| *id == p.id)
            .map(|(_, l)| l.clone())
            .unwrap_or_default();
        row.items = shown
            .iter()
            .map(|x| Item {
                value: Value::String(x.item.clone()),
                label: x.label.clone(),
                help: by_words(&x.by, a),
            })
            .collect();
        row.value = Some(Value::Array(
            shown.iter().map(|x| Value::String(x.item.clone())).collect(),
        ));
        row.default = Some(Value::Array(
            p.default.iter().map(|d| Value::String(d.clone())).collect(),
        ));
        row.modified = mine.places.contains_key(&p.id) || shown.iter().any(|x| x.by != By::Look);
        row.add = addable(a, &r, p);
        out.push(disabled(row, doc));
    }
    let mut row = Row::new("arrange:hidden", Page::Appearance, "Arrange", "list", "Not shown");
    row.help = format!("What {} has and does not show", a.name);
    row.file = file_of(Kind::Victi);
    row.key = format!("look.arrangement.{}.hidden", a.look);
    row.items = r
        .hidden
        .iter()
        .map(|x| Item {
            value: Value::String(x.item.clone()),
            label: x.label.clone(),
            help: by_words(&x.by, a),
        })
        .collect();
    row.value = Some(Value::Array(
        r.hidden.iter().map(|x| Value::String(x.item.clone())).collect(),
    ));
    row.modified = !mine.hidden.is_empty();
    row.add = r
        .places
        .iter()
        .flat_map(|(_, l)| l.iter())
        .filter(|x| arrange::known(&a.table, &a.live, &x.item).is_some_and(|k| k.hide))
        .map(|x| Choice {
            value: x.item.clone(),
            label: x.label.clone(),
        })
        .collect();
    out.push(disabled(row, doc));
    if !r.notes.is_empty() {
        let mut n = Row::new("note:appearance:Arrange", Page::Appearance, "Arrange", "note", "");
        n.help = r.notes.join("\n");
        out.push(n);
    }
    out
}

fn disabled(mut r: Row, doc: &super::store::Doc) -> Row {
    if let Some(e) = &doc.error {
        r.enabled = false;
        r.why = format!("{} has an error: {}", doc.kind.file_name(), e.message);
    }
    r
}

fn context(ctx: &Context) -> Result<&ArrangeContext, String> {
    ctx.arrange
        .as_ref()
        .ok_or_else(|| "the look applied has no places to arrange (a shell look arranges its own)".to_owned())
}

/// A change of the person's arrangement, as the settings interface and
/// Settings ask for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// The item shown in the place (`arrange:PLACE`) at a position (else
    /// last), or not shown (`arrange:hidden`).
    Add { id: String, item: String, at: usize },
    /// The n-th item of a place not shown; of `hidden`, shown again.
    Remove { id: String, n: usize },
    /// Along a place.
    Move { id: String, from: usize, to: usize },
    /// A place, what is not shown, or all of it (`arrange`) as it comes.
    Reset { id: String },
}

fn write_op(look: &str, a: &Arrangement) -> Op {
    if a.is_empty() {
        Op::Remove(key(look))
    } else {
        Op::Set(key(look), Value::Table(a.to_table()))
    }
}

fn apply(store: &mut Store, ctx: &Context, change: Change) -> Result<(), String> {
    store.doc_mut(Kind::Victi).reload();
    let (op, what) = plan(store, context(ctx)?, &change)?;
    store
        .apply(Kind::Victi, &op, &what)
        .map(|_| ())
        .map_err(|r| refused(Kind::Victi, r))
}

fn place_of(id: &str) -> Result<&str, String> {
    id.strip_prefix("arrange:").ok_or_else(|| format!("no list {id}"))
}

/// What a change writes to victi.toml (`[look.arrangement.ID]`, the edit)
/// and the words that say it, or why it cannot be.
pub fn plan(store: &Store, a: &ArrangeContext, change: &Change) -> Result<(Op, String), String> {
    let now = a.resolve(store);
    let (mut mine, _) = person(store, &a.look);
    let label_of = |item: &str| arrange::known(&a.table, &a.live, item).map_or_else(|| item.to_owned(), |k| k.label);
    let (new, what) = match change {
        Change::Add { id, item, at } => {
            let place = place_of(id)?;
            if place == "hidden" {
                (
                    arrange::person_hide(&a.table, &a.live, &mine, item)?,
                    format!("Arrange: {} hidden", label_of(item)),
                )
            } else {
                (
                    arrange::person_place(&a.table, &a.live, &now, &mine, item, place, *at)?,
                    format!("Arrange: {} placed", label_of(item)),
                )
            }
        }
        Change::Remove { id, n } => {
            let place = place_of(id)?;
            if place == "hidden" {
                let x = now
                    .hidden
                    .get(*n)
                    .ok_or_else(|| format!("Not shown has no {}", n + 1))?;
                // Shown again: where the person had it, else where the look has it.
                let item = x.item.clone();
                let label = x.label.clone();
                mine.hidden.retain(|h| *h != item);
                let back = a
                    .table
                    .places
                    .iter()
                    .find(|p| p.default.contains(&item))
                    .map(|p| p.id.clone());
                let after = arrange::resolve(&a.table, a.look_default.as_ref(), &a.layers, &mine, &a.live);
                if after.find(&item).is_none() {
                    let Some(p) = back else {
                        return Err(format!("{label} has no place of its own: add it to one"));
                    };
                    mine = arrange::person_place(&a.table, &a.live, &after, &mine, &item, &p, usize::MAX)?;
                }
                (mine, format!("Arrange: {label} shown"))
            } else {
                let item = now
                    .shown(place)
                    .get(*n)
                    .map(|s| (*s).to_owned())
                    .ok_or_else(|| format!("{place} has no {}", n + 1))?;
                // A spacer or a separator is taken out; anything else is hidden.
                let new = if matches!(
                    arrange::name(&item),
                    Some(arrange::Name::Spacer(_) | arrange::Name::Separator(_))
                ) {
                    for l in mine.places.values_mut() {
                        l.retain(|x| *x != item);
                    }
                    mine
                } else {
                    arrange::person_hide(&a.table, &a.live, &mine, &item)?
                };
                (new, format!("Arrange: {} hidden", label_of(&item)))
            }
        }
        Change::Move { id, from, to } => {
            let place = place_of(id)?;
            if place == "hidden" {
                return Err("Not shown: the order means nothing".into());
            }
            let item = now
                .shown(place)
                .get(*from)
                .map(|s| (*s).to_owned())
                .ok_or_else(|| format!("{place} has no {}", from + 1))?;
            (
                arrange::person_place(&a.table, &a.live, &now, &mine, &item, place, *to)?,
                "Arrange: moved".to_owned(),
            )
        }
        Change::Reset { id } if id == "arrange" => (Arrangement::default(), format!("Arrange: {} as it comes", a.name)),
        Change::Reset { id } => {
            let place = place_of(id)?;
            let new = if place == "hidden" {
                mine.hidden.clear();
                mine
            } else {
                if a.table.place(place).is_none() {
                    return Err(format!("{} has no place {place}", a.name));
                }
                arrange::person_reset_place(&a.table, &mine, place)
            };
            (new, "Arrange: as it comes".to_owned())
        }
    };
    Ok((write_op(&a.look, &new), what))
}

/// `add arrange:PLACE ITEM [AT]`.
pub fn add(store: &mut Store, ctx: &Context, id: &str, text: &str) -> Result<(), String> {
    context(ctx)?;
    place_of(id)?;
    let mut words = text.split_whitespace();
    let item = words.next().ok_or("add arrange:PLACE ITEM [AT]")?;
    let at = match words.next() {
        Some(n) => n
            .parse::<usize>()
            .map_err(|_| format!("“{n}” is not a place in the list"))?,
        None => usize::MAX,
    };
    apply(
        store,
        ctx,
        Change::Add {
            id: id.to_owned(),
            item: item.to_owned(),
            at,
        },
    )
}

/// `remove arrange:PLACE N`: the N-th item not shown (from `hidden`: shown
/// again where the look has it).
pub fn remove(store: &mut Store, ctx: &Context, id: &str, n: usize) -> Result<(), String> {
    apply(store, ctx, Change::Remove { id: id.to_owned(), n })
}

/// `move arrange:PLACE FROM TO`.
pub fn move_to(store: &mut Store, ctx: &Context, id: &str, from: usize, to: usize) -> Result<(), String> {
    apply(
        store,
        ctx,
        Change::Move {
            id: id.to_owned(),
            from,
            to,
        },
    )
}

/// `reset arrange:PLACE` or `reset arrange`.
pub fn reset(store: &mut Store, ctx: &Context, id: &str) -> Result<(), String> {
    apply(store, ctx, Change::Reset { id: id.to_owned() })
}

// ── the context as the shell says it to Settings ────────────────────────

/// Where the shell writes the context of the look applied, for Settings:
/// `$XDG_RUNTIME_DIR/victi-shell/arrange.toml`.
pub fn context_path() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(|d| std::path::PathBuf::from(d).join("victi-shell/arrange.toml"))
}

impl ArrangeContext {
    /// As the shell writes it.
    pub fn to_text(&self) -> String {
        toml::to_string(&Said::from(self)).unwrap_or_default()
    }

    /// As Settings reads it: `None` for what is not one.
    pub fn from_text(text: &str) -> Option<ArrangeContext> {
        let s: Said = toml::from_str(text).ok()?;
        let check = |t: &arrange::Table| -> Result<(), String> {
            for p in &t.places {
                if !arrange::valid_name(&p.id) {
                    return Err(p.id.clone());
                }
            }
            Ok(())
        };
        check(&s.table).ok()?;
        Some(ArrangeContext {
            look: s.look,
            name: s.name,
            table: s.table,
            look_default: s.look_default,
            layers: s.layers,
            live: s.live,
        })
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Said {
    look: String,
    name: String,
    #[serde(default)]
    look_default: Option<Arrangement>,
    #[serde(default)]
    layers: Vec<arrange::Layer>,
    #[serde(default)]
    live: arrange::Live,
    table: arrange::Table,
}

impl From<&ArrangeContext> for Said {
    fn from(c: &ArrangeContext) -> Said {
        Said {
            look: c.look.clone(),
            name: c.name.clone(),
            look_default: c.look_default.clone(),
            layers: c.layers.clone(),
            live: c.live.clone(),
            table: c.table.clone(),
        }
    }
}
