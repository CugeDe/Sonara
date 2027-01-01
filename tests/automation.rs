//! Exercise the real CLI against a private BlueZ stub and a recording pactl.
use anyhow::Result;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::{Child, Command},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};
use zbus::{blocking::Connection, zvariant::ObjectPath};

const SRC: &str = "/org/bluez/hci0/dev_02_01";
const SINK: &str = "0000110b-0000-1000-8000-00805f9b34fb";
const SOURCE: &str = "0000110a-0000-1000-8000-00805f9b34fb";
struct Adapter;
#[zbus::interface(name = "org.bluez.Adapter1")]
impl Adapter {
    #[zbus(property)]
    fn powered(&self) -> bool {
        true
    }
    #[zbus(property, name = "UUIDs")]
    fn uuids(&self) -> Vec<&str> {
        vec![SINK]
    }
}
struct Device(Arc<AtomicUsize>);
#[zbus::interface(name = "org.bluez.Device1")]
impl Device {
    #[zbus(property)]
    fn address(&self) -> &str {
        "02:01"
    }
    #[zbus(property)]
    fn paired(&self) -> bool {
        true
    }
    #[zbus(property, name = "UUIDs")]
    fn uuids(&self) -> Vec<&str> {
        vec![SOURCE]
    }
    fn connect_profile(&self, uuid: &str) {
        assert_eq!(uuid, SOURCE);
        self.0.fetch_add(1, SeqCst);
    }
}
struct Transport(Arc<AtomicBool>);
#[zbus::interface(name = "org.bluez.MediaTransport1")]
impl Transport {
    #[zbus(property)]
    fn device(&self) -> ObjectPath<'_> {
        ObjectPath::try_from(SRC).unwrap()
    }
    #[zbus(property, name = "UUID")]
    fn uuid(&self) -> &str {
        SINK
    }
    #[zbus(property)]
    fn state(&self) -> &str {
        if self.0.load(SeqCst) { "active" } else { "" }
    }
}
struct Watch(Child);
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn wait(seconds: u64, ready: impl Fn() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(
            start.elapsed() < Duration::from_secs(seconds),
            "Timed out waiting for simulated audio"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}
#[test]
#[ignore = "Run with dbus-run-session on a private test bus"]
fn profile_watch() -> Result<()> {
    let bus = Connection::session()?;
    bus.request_name("org.bluez")?;
    let count = Arc::new(AtomicUsize::new(0));
    let active = Arc::new(AtomicBool::new(true));
    let server = bus.object_server();
    server.at("/", zbus::fdo::ObjectManager)?;
    server.at("/org/bluez/hci0", Adapter)?;
    server.at(SRC, Device(count.clone()))?;
    server.at(format!("{SRC}/fd0"), Transport(active.clone()))?;
    let dir = std::env::temp_dir().join(format!("sonara-watch-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let pactl = dir.join("pactl");
    fs::write(
        &pactl,
        r#"#!/bin/sh
case "$1" in
 get-default-sink) echo usb;;
 move-sink-input) echo "$2 $3" >> moves;;
 -f) case "$4" in
   sinks) echo '[{"index":8,"name":"usb"}]';;
   sink-inputs) echo '[{"index":7,"sink":1,"properties":{"node.name":"bluez_input.02_01.0"}},{"index":9,"sink":1,"properties":{"node.name":"bluez_input.02_03.0"}}]';;
 esac;;
 *) exit 1;;
esac
"#,
    )?;
    fs::set_permissions(&pactl, fs::Permissions::from_mode(0o700))?;
    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS")?;
    let cli = |args: &[&str]| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_sonara"));
        cmd.args(args)
            .current_dir(&dir)
            .env("DBUS_SYSTEM_BUS_ADDRESS", &address)
            .env("XDG_CONFIG_HOME", &dir)
            .env("PATH", &dir);
        cmd
    };
    assert!(
        cli(&["profile", "save", "02:01", "8", "reconnect"])
            .status()?
            .success()
    );
    let list = cli(&["profile", "list"]).output()?;
    assert_eq!(list.stdout, b"02:01\treconnect\tusb\n");
    let watch = Watch(cli(&["watch"]).spawn()?);
    let moves = dir.join("moves");
    wait(5, || moves.exists());
    assert_eq!(fs::read_to_string(moves)?, "7 usb\n");
    active.store(false, SeqCst);
    bus.emit_signal(
        None::<&str>,
        SRC,
        "org.bluez.Device1",
        "Disconnected",
        &("org.bluez.Reason.Timeout", "test"),
    )?;
    wait(10, || count.load(SeqCst) == 1);
    assert!(cli(&["profile", "remove", "02:01"]).status()?.success());
    drop(watch);
    fs::remove_dir_all(dir)?;
    Ok(())
}
