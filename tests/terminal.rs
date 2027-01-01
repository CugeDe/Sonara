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
