use std::fs;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use victi_config::*;

const WAIT: Duration = Duration::from_secs(5);

fn next<T>(rx: &Receiver<ConfigEvent<T>>) -> ConfigEvent<T> {
    rx.recv_timeout(WAIT).expect("an event")
}

#[test]
fn new_value_then_garbage_keeps_old_value() {
    let dir = tempfile::tempdir().unwrap();
    let (_h, rx) = watch_channel::<SharedConfig>(dir.path()).unwrap();

    // Initial state: no file, defaults.
    assert_eq!(next(&rx), ConfigEvent::Updated(SharedConfig::default()));

    // Atomic save: temp file + rename.
    let tmp = dir.path().join(".victi.toml.tmp");
    fs::write(&tmp, "version = 1\n[appearance]\nscheme = \"light\"\n").unwrap();
    fs::rename(&tmp, dir.path().join("victi.toml")).unwrap();
    let ConfigEvent::Updated(v) = next(&rx) else { panic!("expected an update") };
    assert_eq!(v.appearance.scheme, Scheme::Light);

    // Garbage: an error, and nothing else is delivered.
    fs::write(dir.path().join("victi.toml"), "this is = = not toml").unwrap();
    let ConfigEvent::Failed(e) = next(&rx) else { panic!("expected an error") };
    assert_eq!(e.line, Some(1));
    assert!(e.file.ends_with("victi.toml"));
    assert!(rx.recv_timeout(Duration::from_millis(500)).is_err(), "no value replaces the old one");

    // A valid file again, even the same value as before, clears the error.
    fs::write(dir.path().join("victi.toml"), "version = 1\n[appearance]\nscheme = \"light\"\n")
        .unwrap();
    let ConfigEvent::Updated(v2) = next(&rx) else { panic!("expected an update") };
    assert_eq!(v2, v);
}

#[test]
fn burst_of_writes_is_one_event_and_other_files_are_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let (_h, rx) = watch_channel::<MetatorConfig>(dir.path()).unwrap();
    assert!(matches!(next(&rx), ConfigEvent::Updated(_)));

    fs::write(dir.path().join("victi.toml"), "garbage = = =").unwrap();
    assert!(rx.recv_timeout(Duration::from_millis(500)).is_err());

    for i in 0..5 {
        fs::write(dir.path().join("metator.toml"), format!("mode = \"stacking\"\n[columns]\ngap = {i}\n"))
            .unwrap();
    }
    let ConfigEvent::Updated(v) = next(&rx) else { panic!() };
    assert_eq!(v.mode, Mode::Stacking);
    assert_eq!(v.columns.gap, 4.0);
    assert!(rx.recv_timeout(Duration::from_millis(500)).is_err(), "one event for the burst");
}

#[test]
fn invalid_at_start_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("victi.toml"), "version = 7\n").unwrap();
    let (_h, rx) = watch_channel::<SharedConfig>(dir.path()).unwrap();
    let ConfigEvent::Failed(e) = next(&rx) else { panic!() };
    assert!(matches!(e.kind, ErrorKind::UnsupportedVersion { found: 7, .. }));
}
