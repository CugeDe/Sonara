use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_sonara"))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env(
            "DBUS_SYSTEM_BUS_ADDRESS",
            "unix:path=/nonexistent/sonara-test",
        )
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn cli_without_display_or_services() {
    let help = run(&["--help"]);
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("--follow"));
    assert!(run(&["--version"]).status.success());
    assert!(!run(&["route"]).status.success());
    assert!(!run(&["pair"]).status.success());
    assert!(!run(&["status"]).status.success());
}

#[cfg(not(feature = "gui"))]
#[test]
fn headless_defaults_to_help() {
    assert_eq!(run(&[]).stdout, run(&["--help"]).stdout);
}

#[test]
fn sbc_without_a_service_manager() {
    let dir = std::env::temp_dir().join(format!("sonara-no-init-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let rule = dir.join("wireplumber/wireplumber.conf.d/90-sonara.conf");
    let change = |mode: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_sonara"))
            .env("XDG_CONFIG_HOME", &dir)
            .env("PATH", &dir)
            .args(["sbc", mode])
            .output()
            .unwrap();
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("Redémarrez WirePlumber"));
    };
    change("on");
    assert!(rule.is_file());
    change("off");
    assert!(!rule.exists());
    std::fs::remove_dir_all(dir).unwrap();
}
