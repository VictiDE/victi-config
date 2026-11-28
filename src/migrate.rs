//! Migration of older files to the current schema version.
//!
//! `STEPS[n - 1]` rewrites a version-`n` table into version `n + 1`. There are
//! no steps yet, because version 1 is the first. When the schema changes,
//! bump [`crate::CURRENT_VERSION`] and append one step.

use crate::CURRENT_VERSION;

/// One migration step: edits the table in place; the caller sets `version`.
pub type Step = fn(&mut toml::Table) -> Result<(), String>;

/// The chain. `STEPS.len()` must equal `CURRENT_VERSION - 1`.
pub const STEPS: &[Step] = &[];

/// Brings a table of `from` to the current version using `steps`.
pub fn migrate_table(table: &mut toml::Table, from: i64, steps: &[Step]) -> Result<(), String> {
    let current = steps.len() as i64 + 1;
    if from < 1 || from > current {
        return Err(format!("no migration from version {from} (supported: 1 to {current})"));
    }
    for v in from..current {
        steps[(v - 1) as usize](table).map_err(|e| format!("migrating from version {v}: {e}"))?;
        table.insert("version".to_owned(), toml::Value::Integer(v + 1));
    }
    Ok(())
}

/// Migrates a file's text from version `from` to the current one. Comments
/// are not kept by this mechanism (the table is rewritten).
pub(crate) fn migrate_source(source: &str, from: i64) -> Result<String, String> {
    debug_assert_eq!(STEPS.len() as u32 + 1, CURRENT_VERSION);
    let mut table: toml::Table = source.parse().map_err(|e: toml::de::Error| e.to_string())?;
    migrate_table(&mut table, from, STEPS)?;
    toml::to_string(&table).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_runs_in_order() {
        fn one(t: &mut toml::Table) -> Result<(), String> {
            t.insert("a".into(), 1.into());
            Ok(())
        }
        fn two(t: &mut toml::Table) -> Result<(), String> {
            let a = t["a"].as_integer().ok_or("no a")?;
            t.insert("b".into(), (a + 1).into());
            Ok(())
        }
        let mut t = toml::Table::new();
        migrate_table(&mut t, 1, &[one, two]).unwrap();
        assert_eq!(t["b"].as_integer(), Some(2));
        assert_eq!(t["version"].as_integer(), Some(3));
        assert!(migrate_table(&mut toml::Table::new(), 4, &[one, two]).is_err());
    }
}
