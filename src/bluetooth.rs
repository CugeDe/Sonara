use anyhow::{Context, Result, bail};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use zbus::{
    blocking::{
        Connection, Proxy,
        fdo::{DBusProxy, ObjectManagerProxy},
    },
    message::Header,
    zvariant::{ObjectPath, OwnedValue},
};
const BLUE: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const SOURCE: &str = "0000110a-0000-1000-8000-00805f9b34fb";
const SINK: &str = "0000110b-0000-1000-8000-00805f9b34fb";
const PATH: &str = "/org/sonara/Agent";
type Props = HashMap<String, OwnedValue>;
fn string(p: &Props, key: &str) -> String {
    p.get(key)
        .and_then(|v| <&str>::try_from(v).ok())
        .unwrap_or_default()
        .into()
}
fn flag(p: &Props, key: &str) -> bool {
    p.get(key)
        .and_then(|v| bool::try_from(v).ok())
        .unwrap_or(false)
}
fn has(p: &Props, uuid: &str) -> bool {
    p.get("UUIDs")
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| Vec::<String>::try_from(v).ok())
        .is_some_and(|ids| ids.iter().any(|id| id == uuid))
}
#[derive(Debug, Default, Clone)]
pub struct Source {
    pub path: String,
    pub address: String,
    pub name: String,
    pub trusted: bool,
    pub state: String,
}
#[derive(Debug, Default, Clone)]
pub struct Radio {
    pub adapter: String,
    pub host: String,
    pub ready: bool,
    pub sources: Vec<Source>,
}
pub fn read(bus: &Connection) -> Result<Radio> {
    let data = ObjectManagerProxy::builder(bus)
        .destination(BLUE)?
        .path("/")?
        .build()?
        .get_managed_objects()?;
    let (path, props) = data
        .iter()
        .filter_map(|(path, item)| Some((path, item.get(ADAPTER)?)))
        .min_by_key(|(p, a)| (!flag(a, "Powered"), p.as_str()))
        .context("Adaptateur Bluetooth introuvable")?;
    let mut radio = Radio {
        adapter: path.to_string(),
        host: string(props, "Alias"),
        ready: flag(props, "Powered") && has(props, SINK),
        sources: vec![],
    };
    for (p, item) in &data {
        let Some(d) = item.get(DEVICE) else { continue };
        if !p.as_str().starts_with(&format!("{path}/")) || !flag(d, "Paired") || !has(d, SOURCE) {
            continue;
        }
        let state = data
            .values()
            .filter_map(|v| v.get("org.bluez.MediaTransport1"))
            .find(|t| {
                let own = t
                    .get("Device")
                    .and_then(|v| <&ObjectPath>::try_from(v).ok());
                own.is_some_and(|o| o.as_str() == p.as_str())
                    && matches!(string(t, "UUID").as_str(), SINK | SOURCE)
            })
            .map(|t| string(t, "State"))
            .unwrap_or_default();
        radio.sources.push(Source {
            path: p.to_string(),
            address: string(d, "Address"),
            name: string(d, "Alias"),
            trusted: flag(d, "Trusted"),
            state,
        });
    }
    radio
        .sources
        .sort_by_key(|p| (p.state.is_empty(), p.state != "active", p.name.clone()));
    Ok(radio)
}
pub fn trust(bus: &Connection, path: &str, yes: bool) -> Result<()> {
    Proxy::new(bus, BLUE, path, DEVICE)?.set_property("Trusted", yes)?;
    Ok(())
}
pub fn connect(bus: &Connection, path: &str) -> Result<()> {
    let _: () = Proxy::new(bus, BLUE, path, DEVICE)?.call("ConnectProfile", &(SOURCE,))?;
    Ok(())
}
#[derive(Clone)]
pub struct Prompt {
    pub code: u32,
    pub device: String,
    pub reply: async_channel::Sender<bool>,
}
#[derive(Default)]
struct Session {
    until: Option<Instant>,
    owner: String,
    adapter: String,
    approved: String,
    prompt: Option<Prompt>,
}
#[derive(Clone, Default)]
pub struct Agent(Arc<Mutex<Session>>);
impl Agent {
    pub fn prompt(&self) -> Option<Prompt> {
        self.0.lock().unwrap().prompt.clone()
    }
    fn allowed(s: &Session, h: &Header<'_>) -> bool {
        h.sender().is_some_and(|n| n.as_str() == s.owner)
            && s.until.is_some_and(|u| u > Instant::now())
    }
}
fn reject() -> zbus::fdo::Error {
    zbus::fdo::Error::AccessDenied("Confirmation refusée".into())
}
#[zbus::interface(name = "org.bluez.Agent1")]
impl Agent {
    async fn request_confirmation(
        &self,
        device: ObjectPath<'_>,
        passkey: u32,
        #[zbus(header)] header: Header<'_>,
    ) -> zbus::fdo::Result<()> {
        let (reply, rx) = async_channel::bounded(1);
        {
            let mut s = self.0.lock().unwrap();
            if !Self::allowed(&s, &header)
                || s.prompt.is_some()
                || !device.as_str().starts_with(&format!("{}/dev_", s.adapter))
            {
                return Err(reject());
            }
            s.prompt = Some(Prompt {
                code: passkey,
                device: device.to_string(),
                reply: reply.clone(),
            });
        }
        let yes = futures_lite::future::race(async { rx.recv().await.unwrap_or(false) }, async {
            async_io::Timer::after(Duration::from_secs(22)).await;
            false
        })
        .await;
        let mut s = self.0.lock().unwrap();
        if !s
            .prompt
            .as_ref()
            .is_some_and(|p| p.reply.same_channel(&reply))
        {
            return Err(reject());
        }
        s.prompt = None;
        if !yes || !Self::allowed(&s, &header) {
            return Err(reject());
        }
        s.approved = device.to_string();
        Ok(())
    }
    fn authorize_service(
        &self,
        device: ObjectPath<'_>,
        uuid: &str,
        #[zbus(header)] header: Header<'_>,
    ) -> zbus::fdo::Result<()> {
        let s = self.0.lock().unwrap();
        if Self::allowed(&s, &header)
            && s.approved == device.as_str()
            && matches!(uuid, SINK | SOURCE)
        {
            Ok(())
        } else {
            Err(reject())
        }
    }
    fn cancel(&self, #[zbus(header)] header: Header<'_>) {
        let mut s = self.0.lock().unwrap();
        if Self::allowed(&s, &header)
            && let Some(p) = s.prompt.take()
        {
            let _ = p.reply.try_send(false);
        }
    }
    fn release(&self, #[zbus(header)] header: Header<'_>) {
        self.cancel(header);
    }
}
pub struct Pairing {
    bus: Connection,
    agent: Agent,
    path: String,
    pairable: bool,
    visible: bool,
    timeout: u32,
    pub end: Instant,
}
fn manager(bus: &Connection) -> Result<Proxy<'_>> {
    Ok(Proxy::new(
        bus,
        BLUE,
        "/org/bluez",
        "org.bluez.AgentManager1",
    )?)
}
impl Pairing {
    pub fn start(bus: &Connection, agent: &Agent) -> Result<Self> {
        let dbus = DBusProxy::new(bus)?;
        if !dbus.name_has_owner(BLUE.try_into()?)?
            && dbus.start_service_by_name(BLUE.try_into()?, 0).is_err()
        {
            if !dbus.name_has_owner("org.freedesktop.systemd1".try_into()?)? {
                bail!(
                    "BlueZ indisponible. Démarrez bluetoothd avec le gestionnaire de services de votre système."
                );
            }
            crate::audio::run("systemctl", &["start", "bluetooth.service"])
                .context("Démarrez BlueZ puis relancez l’association")?;
        }
        let path = read(bus)?.adapter;
        let a = Proxy::new(bus, BLUE, path.as_str(), ADAPTER)?;
        if !a.get_property::<bool>("Powered")? {
            a.set_property("Powered", true)?
        }
        let owner = DBusProxy::new(bus)?
            .get_name_owner(BLUE.try_into()?)?
            .to_string();
        let (pairable, visible, timeout) = (
            a.get_property("Pairable")?,
            a.get_property("Discoverable")?,
            a.get_property("DiscoverableTimeout")?,
        );
        let end = Instant::now() + Duration::from_secs(120);
        let m = manager(bus)?;
        let id = ObjectPath::try_from(PATH)?;
        let _: () = m.call("RegisterAgent", &(&id, "DisplayYesNo"))?;
        let guard = Self {
            bus: bus.clone(),
            agent: agent.clone(),
            path: path.clone(),
            pairable,
            visible,
            timeout,
            end,
        };
        *agent.0.lock().unwrap() = Session {
            until: Some(end),
            owner,
            adapter: path.clone(),
            ..Default::default()
        };
        let _: () = m.call("RequestDefaultAgent", &(id,))?;
        if !pairable {
            a.set_property("Pairable", true)?
        }
        if !visible {
            a.set_property("DiscoverableTimeout", 120u32)?;
            a.set_property("Discoverable", true)?;
        }
        Ok(guard)
    }
}
impl Drop for Pairing {
    fn drop(&mut self) {
        let old = std::mem::take(&mut *self.agent.0.lock().unwrap());
        if let Some(p) = old.prompt {
            let _ = p.reply.try_send(false);
        }
        if let Ok(a) = Proxy::new(&self.bus, BLUE, self.path.as_str(), ADAPTER) {
            if !self.visible {
                let _ = a.set_property("Discoverable", false);
                let _ = a.set_property("DiscoverableTimeout", self.timeout);
            }
            if !self.pairable {
                let _ = a.set_property("Pairable", false);
            }
        }
        if let Ok(m) = manager(&self.bus) {
            let _: zbus::Result<()> =
                m.call("UnregisterAgent", &(ObjectPath::try_from(PATH).unwrap(),));
        }
    }
}
pub fn register(bus: &Connection, agent: Agent) -> Result<()> {
    if !bus.object_server().at(PATH, agent)? {
        bail!("Agent déjà actif")
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Use dbus-run-session -- cargo test -- --include-ignored"]
    fn numeric_comparison() -> Result<()> {
        // Two private bus connections model BlueZ and the receiver.
        let service = Connection::session()?;
        let client = Connection::session()?;
        let agent = Agent::default();
        register(&service, agent.clone())?;
        let remote = Proxy::new(
            &client,
            service.unique_name().unwrap(),
            PATH,
            "org.bluez.Agent1",
        )?;
        let source = ObjectPath::try_from("/radio/dev_01")?;
        let call = || remote.call::<_, _, ()>("RequestConfirmation", &(&source, 42u32));
        assert!(call().is_err());
        assert!(agent.prompt().is_none());
        *agent.0.lock().unwrap() = Session {
            owner: client.unique_name().unwrap().to_string(),
            adapter: "/radio".into(),
            until: Some(Instant::now() + Duration::from_secs(8)),
            ..Default::default()
        };
        for accept in [false, true] {
            let handler = agent.clone();
            let ui = std::thread::spawn(move || {
                for _ in 0..100 {
                    if let Some(p) = handler.prompt() {
                        assert_eq!(p.code, 42);
                        p.reply.try_send(accept).unwrap();
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                panic!("Missing prompt");
            });
            assert_eq!(call().is_ok(), accept);
            ui.join().unwrap();
            assert_eq!(
                remote
                    .call::<_, _, ()>("AuthorizeService", &(&source, SINK))
                    .is_ok(),
                accept
            );
            assert!(
                remote
                    .call::<_, _, ()>("AuthorizeService", &(&source, "other"))
                    .is_err()
            );
        }
        Ok(())
    }
}
