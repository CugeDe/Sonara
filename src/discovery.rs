//! DNS-SD via Avahi. Never advertise invitations or credentials.
use anyhow::{Context, Result};
use std::net::{Ipv4Addr, SocketAddrV4};
const SERVICE: &str = "_sonara._tcp";
fn parse(text: &str) -> Vec<String> {
    let mut urls = Vec::new();
    for line in text.lines() {
        let fields: Vec<_> = line.split(';').collect();
        if let ["=", _, "IPv4", _, SERVICE, "local", _, ip, port, ..] = fields.as_slice()
            && let Ok(ip) = ip.parse::<Ipv4Addr>()
            && ip.is_private()
            && let Ok(port) = port.parse::<u16>()
            && port != 0
        {
            urls.push(format!("http://{}", SocketAddrV4::new(ip, port)));
        }
    }
    urls.sort();
    urls.dedup();
    urls
}
pub fn browse() -> Result<Vec<String>> {
    Ok(parse(
        &crate::audio::run("avahi-browse", &["-prtk", SERVICE])
            .context("Vérifiez avahi-browse et avahi-daemon")?,
    ))
}
#[cfg(feature = "server")]
pub fn publish(addr: SocketAddrV4) -> Result<zbus::blocking::Connection> {
    let links: Vec<serde_json::Value> = serde_json::from_str(&crate::audio::run(
        "ip",
        &["-j", "-4", "address", "show", "up"],
    )?)?;
    let interface = links
        .iter()
        .find(|link| {
            link["addr_info"]
                .as_array()
                .is_some_and(|infos| infos.iter().any(|i| i["local"] == addr.ip().to_string()))
        })
        .and_then(|link| link["ifindex"].as_i64())
        .context("Interface mDNS introuvable")?;
    let bus = zbus::blocking::Connection::system()?;
    register(&bus, addr, i32::try_from(interface)?)?;
    Ok(bus)
}
#[cfg(feature = "server")]
fn register(bus: &zbus::blocking::Connection, addr: SocketAddrV4, interface: i32) -> Result<()> {
    use zbus::{blocking::Proxy, zvariant::OwnedObjectPath};
    let service = "org.freedesktop.Avahi";
    let server = Proxy::new(bus, service, "/", "org.freedesktop.Avahi.Server")?;
    let path: OwnedObjectPath = server.call("EntryGroupNew", &())?;
    let group = Proxy::new(bus, service, path, "org.freedesktop.Avahi.EntryGroup")?;
    let name = format!("Sonara {addr}");
    let _: () = group.call(
        "AddService",
        &(
            interface,
            0i32,
            0u32,
            name,
            SERVICE,
            "",
            "",
            addr.port(),
            Vec::<Vec<u8>>::new(),
        ),
    )?;
    let _: () = group.call("Commit", &())?;
    Ok(())
}
#[test]
fn private_services_only() {
    let rows = "=;wlan0;IPv4;Salon;_sonara._tcp;local;test.local;192.168.1.5;8787;
=;eth0;IPv4;Nom;_sonara._tcp;local;x;192.168.1.5;8787;
=;eth0;IPv4;Nom;_sonara._tcp;local;x;8.8.8.8;8787;
=;eth0;IPv4;Nom;_sonara._tcp;local;x;10.0.0.4;0;
=;eth0;IPv4;Nom;_http._tcp;local;x;10.0.0.8;80;";
    assert_eq!(parse(rows), ["http://192.168.1.5:8787"]);
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicU8, Ordering::SeqCst},
    };
    use zbus::{blocking::Connection, zvariant::ObjectPath};
    struct Server;
    #[zbus::interface(name = "org.freedesktop.Avahi.Server")]
    impl Server {
        fn entry_group_new(&self) -> ObjectPath<'_> {
            ObjectPath::try_from("/entry").unwrap()
        }
    }
    struct Group(Arc<AtomicU8>);
    #[allow(clippy::too_many_arguments)]
    #[zbus::interface(name = "org.freedesktop.Avahi.EntryGroup")]
    impl Group {
        fn add_service(
            &self,
            interface: i32,
            protocol: i32,
            flags: u32,
            name: &str,
            kind: &str,
            domain: &str,
            host: &str,
            port: u16,
            txt: Vec<Vec<u8>>,
        ) {
            if (interface, protocol, flags, port) == (7, 0, 0, 8787)
                && name == "Sonara 192.168.1.2:8787"
                && kind == SERVICE
                && host.is_empty()
                && domain.is_empty()
                && txt.is_empty()
            {
                self.0.store(1, SeqCst);
            }
        }
        fn commit(&self) {
            self.0.fetch_add(1, SeqCst);
        }
    }
    #[test]
    #[ignore = "Run with dbus-run-session on a private test bus"]
    fn mdns_advertisement() -> Result<()> {
        let service = Connection::session()?;
        service.request_name("org.freedesktop.Avahi")?;
        let calls = Arc::new(AtomicU8::new(0));
        service.object_server().at("/", Server)?;
        service.object_server().at("/entry", Group(calls.clone()))?;
        register(&Connection::session()?, "192.168.1.2:8787".parse()?, 7)?;
        assert_eq!(calls.load(SeqCst), 2);
        Ok(())
    }
}
