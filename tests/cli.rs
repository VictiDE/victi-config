use std::path::Path;
use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_victi-config"))
        .args(args)
        .output()
        .unwrap()
}

fn files(n: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/files")
        .join(n)
        .display()
        .to_string()
}

#[test]
fn check_good_and_bad() {
    let ok = run(&["check", &files("good-victi.toml"), &files("good-metator.toml")]);
    assert!(ok.status.success());
    let bad = run(&["check", &files("good-victi.toml"), &files("bad-metator-key.toml")]);
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(stderr.contains("bad-metator-key.toml:4:"), "{stderr}");
}

#[test]
fn defaults_prints_the_file() {
    let out = run(&["defaults", "metator"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("[[bindings]]"));
    assert!(!run(&["defaults", "nope"]).status.success());
}

#[test]
fn check_the_limen_and_shell_files() {
    let ok = run(&["check", &files("good-limen.toml"), &files("good-shell.toml")]);
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    let bad = run(&["check", &files("bad-limen-scale.toml"), &files("bad-shell-module.toml")]);
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(stderr.contains("bad-limen-scale.toml:5:"), "{stderr}");
    assert!(stderr.contains("bad-shell-module.toml:4:"), "{stderr}");
}

#[test]
fn defaults_prints_the_limen_and_shell_files() {
    for (name, text) in [
        ("limen", "[input.keyboard]"),
        ("shell", "[bar.clock]"),
        ("limen.toml", "[xwayland]"),
        ("shell.toml", "[launcher]"),
    ] {
        let out = run(&["defaults", name]);
        assert!(out.status.success(), "{name}");
        assert!(String::from_utf8_lossy(&out.stdout).contains(text), "{name}");
    }
}

#[test]
fn defaults_output_passes_check() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["victi", "metator", "limen", "shell"] {
        let out = run(&["defaults", name]);
        let path = dir.path().join(format!("{name}.toml"));
        std::fs::write(&path, &out.stdout).unwrap();
        let checked = run(&["check", &path.display().to_string()]);
        assert!(
            checked.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&checked.stderr)
        );
    }
}

#[test]
fn check_the_rules_and_pointer_bindings() {
    let ok = run(&["check", &files("good-metator-rules.toml")]);
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    let bad = run(&[
        "check",
        &files("bad-metator-rule-no-matcher.toml"),
        &files("bad-metator-pointer-duplicate.toml"),
        &files("bad-metator-rule-opacity.toml"),
    ]);
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(stderr.contains("bad-metator-rule-no-matcher.toml:7:"), "{stderr}");
    assert!(stderr.contains("needs at least one of app_id or title"), "{stderr}");
    assert!(stderr.contains("bad-metator-pointer-duplicate.toml:12:"), "{stderr}");
    assert!(stderr.contains("bad-metator-rule-opacity.toml:5:"), "{stderr}");
}

#[test]
fn the_metator_defaults_show_the_new_tables() {
    let out = run(&["defaults", "metator"]);
    let text = String::from_utf8_lossy(&out.stdout);
    for part in [
        "[focus]",
        "[[pointer_bindings]]",
        "# [[rules]]",
        "focus-workspace",
        "toggle-maximize",
    ] {
        assert!(text.contains(part), "{part}");
    }
}

#[test]
fn check_the_frames() {
    let ok = run(&["check", &files("good-metator-frames.toml")]);
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    let bad = run(&[
        "check",
        &files("bad-metator-frames-buttons.toml"),
        &files("bad-metator-frames-rule-no-matcher.toml"),
    ]);
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(stderr.contains("bad-metator-frames-buttons.toml:4:"), "{stderr}");
    assert!(
        stderr.contains("bad-metator-frames-rule-no-matcher.toml:7:"),
        "{stderr}"
    );
}

#[test]
fn the_metator_defaults_show_the_frames() {
    let out = run(&["defaults", "metator"]);
    let text = String::from_utf8_lossy(&out.stdout);
    for part in [
        "[frames]",
        "tiled = \"border\"",
        "buttons = \":minimize,maximize,close\"",
        "# [[frames.rules]]",
        "action = \"switcher-next\"",
        "action = \"toggle-overview\"",
    ] {
        assert!(text.contains(part), "{part}");
    }
}

#[test]
fn the_shell_defaults_show_the_lock() {
    let out = run(&["defaults", "shell"]);
    let text = String::from_utf8_lossy(&out.stdout);
    for part in [
        "[lock]",
        "idle_after = 300",
        "monitors_off_after = 600",
        "pam_service = \"victi-lock\"",
        "lock_before_sleep = true",
        "keep_warm = 60",
        "follow_look = true",
        "media_title = false",
    ] {
        assert!(text.contains(part), "{part}");
    }
    let bad = run(&["check", &files("bad-shell-lock-pam-service.toml")]);
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(stderr.contains("bad-shell-lock-pam-service.toml:5:"), "{stderr}");
}

#[test]
fn the_defaults_show_the_whole_session() {
    let shell = run(&["defaults", "shell"]);
    let text = String::from_utf8_lossy(&shell.stdout);
    for part in [
        "modules_left = [\"workspaces\", \"title\"]",
        "modules_right = [\"tray\", \"night_light\", \"network\", \"volume\", \"battery\"]",
        "show_date = true",
        "do_not_disturb = false",
    ] {
        assert!(text.contains(part), "{part}");
    }
    let metator = run(&["defaults", "metator"]);
    let text = String::from_utf8_lossy(&metator.stdout);
    for part in ["Super+D", "Super+L", "Super+N", "Super+B", "\"victi-lock\""] {
        assert!(text.contains(part), "{part}");
    }
}

#[test]
fn check_the_layout_files() {
    let ok = run(&["check", &files("good-metator-layout.toml")]);
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    let bad = run(&["check", &files("bad-metator-workspace-duplicate.toml")]);
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(stderr.contains("bad-metator-workspace-duplicate.toml:10:"), "{stderr}");
    let defaults = run(&["defaults", "metator"]);
    assert!(String::from_utf8_lossy(&defaults.stdout).contains("[layout.master_stack]"));
}

#[test]
fn the_shell_defaults_show_the_features() {
    let shell = run(&["defaults", "shell"]);
    let text = String::from_utf8_lossy(&shell.stdout);
    for part in [
        "[wallpaper]",
        "mode = \"default\"",
        "[wallpaper.outputs.DP-1]",
        "[osd]",
        "timeout_ms = 1600",
        "[session]",
        "countdown = 10",
        "lock_command = [\"victi-lock\"]",
        "[screenshot]",
        "file_name = \"Screenshot_%Y-%m-%d_%H-%M-%S.png\"",
        "[clipboard]",
        "max_bytes = 67108864",
        "[player]",
        "lyrics = false",
        "[shell]",
        "host = true",
    ] {
        assert!(text.contains(part), "{part}");
    }
    let metator = run(&["defaults", "metator"]);
    let text = String::from_utf8_lossy(&metator.stdout);
    for part in [
        "XF86AudioMicMute",
        "Super+Shift+S",
        "Super+Escape",
        "Super+V",
        "\"screenshot\"",
    ] {
        assert!(text.contains(part), "{part}");
    }
}

#[test]
fn check_the_feature_files() {
    let ok = run(&["check", &files("good-shell-features.toml")]);
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    for (name, at) in [
        (
            "bad-shell-wallpaper-picture.toml",
            "bad-shell-wallpaper-picture.toml:6:",
        ),
        ("bad-shell-clipboard-bytes.toml", "bad-shell-clipboard-bytes.toml:5:"),
        (
            "bad-shell-component-builtin.toml",
            "bad-shell-component-builtin.toml:4:",
        ),
    ] {
        let bad = run(&["check", &files(name)]);
        assert!(!bad.status.success(), "{name}");
        let stderr = String::from_utf8_lossy(&bad.stderr);
        assert!(stderr.contains(at), "{stderr}");
    }
}

#[test]
fn check_the_switch_layout_files() {
    let ok = run(&["check", &files("good-metator-switch-layout.toml")]);
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    let bad = run(&["check", &files("bad-metator-switch-layout.toml")]);
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(stderr.contains("bad-metator-switch-layout.toml:4:"), "{stderr}");
    assert!(stderr.contains("keyboard_layout"), "{stderr}");
}
