//! The settings as a person changes them: the catalogue of every setting
//! (its file, key, kind of control, range or choices, label and
//! explanation), edits of a file that keep its comments, the four files
//! read, validated and written atomically, and the interface any program
//! shows and changes them through ([`iface`]).
//!
//! VictiDE's Settings window and the shell's supervisor (`victi-shell msg
//! settings …`, which a look's own settings use) both read and write through
//! this module, so a setting is checked and written one way wherever it is
//! changed.

pub mod actions;
pub mod arrangement;
pub mod catalog;
pub mod edit;
pub mod iface;
pub mod lists;
pub mod records;
pub mod store;
pub mod words;
pub mod xkb;
