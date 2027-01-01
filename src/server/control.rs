//! All blocking BlueZ and pactl access is serialized outside the HTTP runtime.
use crate::{
    audio::{self, Audio},
    bluetooth::{self, Radio},
    profiles::{self, Mode},
};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch};
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::ObjectPath,
};

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Route {
        source: String,
        output: String,
    },
    Save {
        source: String,
        output: String,
        mode: Mode,
    },
    Forget {
        source: String,
    },
    Unlink,
    Connect {
        source: String,
    },
    Disconnect {
        source: String,
    },
    Volume {
        source: String,
        percent: u8,
    },
    Mute {
        source: String,
        muted: bool,
    },
}
pub struct Request(pub Command, pub oneshot::Sender<Result<Value>>);
pub type Queue = mpsc::Sender<Request>;
pub type Updates = watch::Receiver<Value>;

#[derive(Default)]
struct Controller {
    automation: profiles::Automation,
    guard: Option<std::fs::File>,
    following: Option<(String, String)>,
    demo: bool,
    mock: Value,
}
impl Controller {
    fn new(demo: bool) -> Self {
        Self {
            automation: Default::default(),
            guard: None,
            demo,
            following: None,
            mock: json!({
                "profiles":{},"demo":true,"host":"Salon","ready":true,"following":null,
                "sources":[
                    {"id":"phone","name":"Téléphone","state":"active","codec":"SBC","volume":56,"muted":false,"output":"usb"},
                    {"id":"tablet","name":"Tablette","state":"","volume":null,"output":null}
                ],
                "outputs":[{"id":"usb","name":"Enceintes USB","running":true,"muted":false},
                    {"id":"hdmi","name":"Écran HDMI","running":false,"muted":false},
                    {"id":"headset","name":"Casque filaire","running":false,"muted":false}]
            }),
        }
    }
    fn demo_command(&mut self, cmd: Command) -> Result<()> {
        if matches!(cmd, Command::Unlink) {
            self.mock["following"] = Value::Null;
            return Ok(());
        }
        let src = match &cmd {
            Command::Save { source, .. }
            | Command::Forget { source }
            | Command::Connect { source }
            | Command::Disconnect { source }
            | Command::Volume { source, .. }
            | Command::Mute { source, .. }
            | Command::Route { source, .. } => source,
            Command::Unlink => unreachable!(),
        };
        let idx = self.mock["sources"]
            .as_array()
            .unwrap()
            .iter()
            .position(|s| s["id"] == *src)
            .context("Source inconnue")?;
        match cmd {
            Command::Save {
                source,
                output,
                mode,
            } => {
                ensure!(
                    self.mock["outputs"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|o| o["id"] == output),
                    "Sortie inconnue"
                );
                self.mock["profiles"][&source] = json!({"output":output,"mode":mode});
            }
            Command::Forget { source } => {
                self.mock["profiles"]
                    .as_object_mut()
                    .unwrap()
                    .remove(&source)
                    .context("Profil inconnu")?;
            }
            Command::Route { source, output } => {
                let outputs = self.mock["outputs"].as_array_mut().unwrap();
                ensure!(outputs.iter().any(|o| o["id"] == output), "Sortie inconnue");
                for o in outputs {
                    o["running"] = json!(o["id"] == output);
                }
                let s = &mut self.mock["sources"][idx];
                s["output"] = json!(output);
                s["state"] = json!("active");
                s["codec"] = json!("SBC");
                if s["volume"].is_null() {
                    s["volume"] = json!(50);
                }
                self.mock["following"] = json!({"source":source,"output":output});
            }
            Command::Connect { .. } => self.mock["sources"][idx]["state"] = json!("idle"),
            Command::Disconnect { source } => {
                if self.mock["following"]["source"] == source {
                    self.mock["following"] = Value::Null;
                }
                let s = &mut self.mock["sources"][idx];
                s["state"] = json!("");
                s["volume"] = Value::Null;
                s["output"] = Value::Null;
            }
            Command::Volume { percent, .. } => {
                ensure!(percent <= 100, "Volume hors limites");
                self.mock["sources"][idx]["volume"] = json!(percent);
            }
            Command::Mute { muted, .. } => self.mock["sources"][idx]["muted"] = json!(muted),
            Command::Unlink => unreachable!(),
        }
        Ok(())
    }
    fn apply(&mut self, bus: &Connection, cmd: Command) -> Result<()> {
        let radio = bluetooth::read(bus)?;
        let find = |id: &str| {
            radio
                .sources
                .iter()
                .find(|s| s.address == id)
                .context("Source absente ou non appairée")
        };
        match cmd {
            Command::Save {
                source,
                output,
                mode,
            } => profiles::save(&source, &output, mode, &radio, &Audio::read()?)?,
            Command::Forget { source } => {
                find(&source)?;
                profiles::remove(&source)?;
            }
            Command::Route { source, output } => {
                let src = find(&source)?;
                let a = Audio::read()?;
                ensure!(radio.ready, "Réception A2DP indisponible");
                ensure!(
                    a.outputs.iter().any(|o| o.id == output),
                    "Sortie indisponible"
                );
                let next = if self.following.as_ref().is_some_and(|(s, _)| s == &source) {
                    None
                } else {
                    Some(profiles::follow(&source)?)
                };
                if src.state.is_empty() {
                    bluetooth::connect(bus, &src.path)?;
                }
                a.route(&source, &output)?;
                if next.is_some() {
                    self.guard = next;
                }
                self.following = Some((source, output));
            }
            Command::Unlink => {
                self.following = None;
                self.guard = None;
            }
            Command::Connect { source } => {
                let src = find(&source)?;
                ensure!(radio.ready, "Réception A2DP indisponible");
                if src.state.is_empty() {
                    bluetooth::connect(bus, &src.path)?;
                }
            }
            Command::Disconnect { source } => {
                let src = find(&source)?;
                profiles::cancel(&source)?;
                if !src.state.is_empty() {
                    let _: () = Proxy::new(
                        bus,
                        "org.bluez",
                        ObjectPath::try_from(src.path.as_str())?,
                        "org.bluez.Device1",
                    )?
                    .call(
                        "DisconnectProfile",
                        &("0000110a-0000-1000-8000-00805f9b34fb",),
                    )?;
                }
                if self.following.as_ref().is_some_and(|(s, _)| s == &source) {
                    self.following = None;
                    self.guard = None;
                }
            }
            Command::Volume { ref source, .. } | Command::Mute { ref source, .. } => {
                find(source)?;
                let (op, value) = match cmd {
                    Command::Volume { percent, .. } if percent <= 100 => {
                        ("set-sink-input-volume", format!("{percent}%"))
                    }
                    Command::Mute { muted, .. } => {
                        ("set-sink-input-mute", u8::from(muted).to_string())
                    }
                    _ => bail!("Volume hors limites"),
                };
                let a = Audio::read()?;
                let mut count = 0;
                for i in a.matching(source) {
                    audio::run("pactl", &[op, &i.idx.to_string(), &value])?;
                    count += 1;
                }
                ensure!(count > 0, "Aucun flux en lecture");
            }
        }
        Ok(())
    }
    fn snapshot(&self, radio: Radio, a: Audio) -> Result<Value> {
        let mut warning = None;
        if let Some((s, o)) = &self.following
            && radio.sources.iter().any(|v| v.address == *s)
        {
            if a.outputs.iter().any(|v| v.id == *o) {
                a.route(s, o)?;
            } else {
                warning = Some("La sortie suivie est indisponible.");
            }
        }
        let sources: Vec<_> = radio
            .sources
            .iter()
            .map(|s| {
                let i = a.matching(&s.address).next();
                let out = i.and_then(|i| a.outputs.iter().find(|o| o.idx == i.sink));
                json!({"id":s.address,"name":s.name,"state":s.state,"codec":i.map(|i|&i.codec),
                "volume":i.and_then(|i|i.volume),"muted":i.is_some_and(|i|i.muted),
                "paused":i.is_some_and(|i|i.paused),"output":out.map(|o| &o.id)})
            })
            .collect();
        let outputs: Vec<_> = a
            .outputs
            .iter()
            .map(|o| json!({"id":o.id,"name":o.name,"muted":o.muted,"running":o.running}))
            .collect();
        Ok(
            json!({"host":radio.host,"ready":radio.ready,"demo":false,"sources":sources,"outputs":outputs,
            "following":self.following.as_ref().map(|(s,o)|json!({"source":s,"output":o})),"warning":warning}),
        )
    }
    fn tick(&mut self, bus: Option<&Connection>, cmd: Option<Command>) -> Result<Value> {
        if self.demo {
            if let Some(c) = cmd {
                self.demo_command(c)?;
            }
            return Ok(self.mock.clone());
        }
        let bus = bus.context("D-Bus indisponible")?;
        if let Some(c) = cmd {
            self.apply(bus, c)?;
        }
        let radio = bluetooth::read(bus)?;
        let a = Audio::read()?;
        let loaded = profiles::load();
        let mut warning = loaded.as_ref().err().map(|e| e.to_string());
        let list = loaded.unwrap_or_default();
        if let Err(e) = self.automation.tick(
            bus,
            &radio,
            &a,
            &list,
            self.following.as_ref().map(|(s, _)| s.as_str()),
        ) {
            warning = Some(e.to_string());
        }
        let mut list = list;
        list.retain(|address, _| radio.sources.iter().any(|s| &s.address == address));
        let mut state = self.snapshot(radio, a)?;
        state["profiles"] = json!(list);
        if warning.is_some() {
            state["warning"] = json!(warning);
        }
        Ok(state)
    }
}

pub fn spawn(demo: bool) -> (Queue, Updates) {
    let (tx, mut rx) = mpsc::channel::<Request>(8);
    let (send, state) = watch::channel(json!({"loading":true}));
    std::thread::spawn(move || {
        let mut ctl = Controller::new(demo);
        let mut bus = None;
        loop {
            if !demo && bus.is_none() {
                bus = Connection::system().ok();
            }
            let req = rx.try_recv().ok();
            let (cmd, reply) = match req {
                Some(Request(c, r)) => (Some(c), Some(r)),
                None => (None, None),
            };
            let result = ctl.tick(bus.as_ref(), cmd);
            match &result {
                Ok(v) => {
                    send.send_if_modified(|old| {
                        if old != v {
                            *old = v.clone();
                            true
                        } else {
                            false
                        }
                    });
                }
                Err(e) if reply.is_none() => {
                    ctl.automation.reset();
                    bus = None;
                    eprintln!("Sonara : {e}");
                    send.send_replace(json!({"error":"Vérifiez BlueZ et PipeWire sur le PC."}));
                }
                _ => {}
            }
            if let Some(reply) = reply {
                let _ = reply.send(result);
            }
            if rx.is_closed() {
                break;
            }
            for _ in 0..20 {
                if !rx.is_empty() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    });
    (tx, state)
}

#[test]
fn demo_routing() {
    let mut c = Controller::new(true);
    let mut run = |cmd: Value| c.tick(None, Some(serde_json::from_value(cmd).unwrap()));
    assert!(run(json!({"action":"volume","source":"phone","percent":101})).is_err());
    assert!(run(json!({"action":"connect","source":"unknown"})).is_err());
    let v = run(json!({"action":"route","source":"phone","output":"hdmi"})).unwrap();
    assert_eq!(v["following"]["output"], "hdmi");
    assert!(run(json!({"action":"unlink"})).unwrap()["following"].is_null());
}
