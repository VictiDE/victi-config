use std::fmt;
use std::path::{Path, PathBuf};

/// What went wrong, coarsely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorKind {
    /// The file could not be read.
    Io,
    /// Not valid TOML.
    Syntax,
    /// Valid TOML, but a key, type or value is wrong.
    Invalid,
    /// The file is from a newer schema version than this crate supports.
    UnsupportedVersion { found: i64, supported: u32 },
    /// An older file could not be migrated.
    Migration,
}

/// An error in a configuration file: where it is and what was expected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    pub file: PathBuf,
    /// 1-based.
    pub line: Option<usize>,
    /// 1-based, in characters.
    pub column: Option<usize>,
    pub kind: ErrorKind,
    pub message: String,
}

impl ConfigError {
    pub(crate) fn new(file: &Path, kind: ErrorKind, message: impl Into<String>) -> Self {
        ConfigError {
            file: file.to_owned(),
            line: None,
            column: None,
            kind,
            message: message.into(),
        }
    }

    pub(crate) fn at_offset(
        file: &Path,
        source: &str,
        offset: usize,
        kind: ErrorKind,
        message: impl Into<String>,
    ) -> Self {
        let offset = offset.min(source.len());
        let before = source.get(..offset).unwrap_or("");
        let line = before.matches('\n').count() + 1;
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        let column = before[line_start..].chars().count() + 1;
        ConfigError {
            line: Some(line),
            column: Some(column),
            ..ConfigError::new(file, kind, message)
        }
    }

    pub(crate) fn from_toml(file: &Path, source: &str, e: &toml::de::Error) -> Self {
        let kind = ErrorKind::Invalid;
        let msg = e.message().trim_end().to_owned();
        match e.span() {
            Some(span) => Self::at_offset(file, source, span.start, kind, msg),
            None => Self::new(file, kind, msg),
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file.display())?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
            if let Some(col) = self.column {
                write!(f, ":{col}")?;
            }
        }
        write!(f, ": {}", self.message)
    }
}

impl std::error::Error for ConfigError {}

impl ConfigError {
    /// For files whose name is not a known config file.
    pub fn unknown_file(path: &Path) -> Self {
        ConfigError::new(
            path,
            ErrorKind::Invalid,
            "not a known config file (expected victi.toml, metator.toml, limen.toml or shell.toml)",
        )
    }
}
