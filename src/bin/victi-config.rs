// The same file in every VictiDE program: never reformatted here (see its head).
#[rustfmt::skip]
#[path = "../victi_version.rs"]
mod victi_version;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use victi_config::{
    ConfigError, ConfigFile, LimenConfig, MetatorConfig, SharedConfig, ShellConfig, config_dir, load_file,
};

const USAGE: &str = "usage:
  victi-config --version         VictiDE's version and the revision this was built from
  victi-config check [FILE...]   validate files (default: the files in the config directory)
  victi-config defaults <name>   print a default file; name is victi, metator, limen or shell";

/// Checks one file; what loading read differently from how it is written
/// (an older `metator.toml`), as notes.
fn check_one(path: &Path) -> Result<Vec<String>, ConfigError> {
    // The file is recognised by its name: `victi.toml`, `metator.toml`,
    // `limen.toml`, `shell.toml`, or anything containing "victi" / "metator" /
    // "limen" / "shell" (e.g. `bad-metator-key.toml`).
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name.contains("metator") {
        load_file::<MetatorConfig>(path).map(|c| c.notices)
    } else if name.contains("limen") {
        load_file::<LimenConfig>(path).map(|_| Vec::new())
    } else if name.contains("shell") {
        load_file::<ShellConfig>(path).map(|_| Vec::new())
    } else if name.contains("victi") {
        load_file::<SharedConfig>(path).map(|_| Vec::new())
    } else {
        Err(ConfigError::unknown_file(path))
    }
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--version") => {
            println!("{}", victi_version::line("victi-config"));
            ExitCode::SUCCESS
        }
        Some("check") => {
            let mut files: Vec<PathBuf> = args.map(PathBuf::from).collect();
            if files.is_empty() {
                let Some(dir) = config_dir() else {
                    eprintln!("cannot find the config directory (HOME is not set)");
                    return ExitCode::from(2);
                };
                files = [
                    SharedConfig::FILE_NAME,
                    MetatorConfig::FILE_NAME,
                    LimenConfig::FILE_NAME,
                    ShellConfig::FILE_NAME,
                ]
                .iter()
                .map(|n| dir.join(n))
                .collect();
            }
            let mut failed = false;
            for f in &files {
                match check_one(f) {
                    Ok(notes) => {
                        println!("{}: ok", f.display());
                        for note in notes {
                            println!("  note: {note}");
                        }
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        failed = true;
                    }
                }
            }
            if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
        }
        Some("defaults") => match args.next().as_deref() {
            Some("victi" | "victi.toml") => {
                print!("{}", SharedConfig::DEFAULTS_TOML);
                ExitCode::SUCCESS
            }
            Some("metator" | "metator.toml") => {
                print!("{}", MetatorConfig::DEFAULTS_TOML);
                ExitCode::SUCCESS
            }
            Some("limen" | "limen.toml") => {
                print!("{}", LimenConfig::DEFAULTS_TOML);
                ExitCode::SUCCESS
            }
            Some("shell" | "shell.toml") => {
                print!("{}", ShellConfig::DEFAULTS_TOML);
                ExitCode::SUCCESS
            }
            _ => {
                eprintln!("{USAGE}");
                ExitCode::from(2)
            }
        },
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
