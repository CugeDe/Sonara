use crate::{
    audio::{self, Audio},
    bluetooth,
    profiles::{self, Mode},
};
use anyhow::Result;
use bluetooth::{Agent, Pairing, Radio};
use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use zbus::blocking::Connection;

#[path = "ui.rs"]
mod ui;

#[derive(Default)]
struct State {
    profiles: profiles::Profiles,
    radio: Radio,
    audio: Audio,
    pairing: u64,
    sbc: bool,
    route: Option<(String, String)>,
    error: String,
}
enum Action {
    Save(String, String, Mode),
    Forget(String),
    Discover,
    Pair,
    Stop,
    Trust(String, bool),
    Link(String, String),
    Sbc(bool),
    Unlink,
    Quit,
}
enum Event {
    Servers(Vec<String>),
    State(Box<State>),
    Message(String),
}
fn snapshot(bus: &Connection) -> Result<State> {
    if !zbus::blocking::fdo::DBusProxy::new(bus)?.name_has_owner("org.bluez".try_into()?)? {
        anyhow::bail!("Bluetooth arrêté. Cliquez sur « Associer » pour le démarrer.");
    }
    Ok(State {
        radio: bluetooth::read(bus)?,
        audio: Audio::read()?,
        sbc: audio::config()?.exists(),
        ..Default::default()
    })
}

fn worker(
    agent: Agent,
    requests: mpsc::Receiver<Action>,
    events: async_channel::Sender<Event>,
) -> Result<()> {
    let bus = Connection::system()?;
    bluetooth::register(&bus, agent.clone())?;
    let mut pairing: Option<Pairing> = None;
    let mut automation = profiles::Automation::default();
    let mut _guard = None;
    let mut route: Option<(String, String)> = None;
    loop {
        if pairing.as_ref().is_some_and(|p| p.end <= Instant::now()) {
            pairing = None;
        }
        let mut state = snapshot(&bus).unwrap_or_else(|e| State {
            error: e.to_string(),
            ..Default::default()
        });
        state.pairing = pairing.as_ref().map_or(0, |p| {
            p.end.saturating_duration_since(Instant::now()).as_secs() + 1
        });
        if let Some((address, dest)) = &route
            && state.radio.sources.iter().any(|p| p.address == *address)
            && let Err(e) = state.audio.route(address, dest)
        {
            state.error = e.to_string();
        }
        match profiles::load() {
            Ok(list) => state.profiles = list,
            Err(e) => state.error = e.to_string(),
        }
        if let Err(e) = automation.tick(
            &bus,
            &state.radio,
            &state.audio,
            &state.profiles,
            route.as_ref().map(|(s, _)| s.as_str()),
        ) {
            state.error = e.to_string();
        }
        state.route = route.clone();
        if events.send_blocking(Event::State(Box::new(state))).is_err() {
            break;
        }
        let action = match requests.recv_timeout(Duration::from_secs(1)) {
            Ok(Action::Quit) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Ok(a) => a,
        };
        let result = (|| -> Result<()> {
            match action {
                Action::Save(s, o, m) => {
                    let current = snapshot(&bus)?;
                    profiles::save(&s, &o, m, &current.radio, &current.audio)?;
                }
                Action::Forget(s) => profiles::remove(&s)?,
                Action::Discover => {
                    let tx = events.clone();
                    thread::spawn(move || {
                        let result = crate::discovery::browse()
                            .map_or_else(|e| Event::Message(e.to_string()), Event::Servers);
                        let _ = tx.send_blocking(result);
                    });
                }
                Action::Pair => {
                    if pairing.is_none() {
                        pairing = Some(Pairing::start(&bus, &agent)?);
                    }
                }
                Action::Stop => pairing = None,
                Action::Unlink => {
                    route = None;
                    _guard = None;
                }
                Action::Trust(path, yes) => bluetooth::trust(&bus, &path, yes)?,
                Action::Sbc(enable) => {
                    if let Some(notice) = audio::sbc(enable)? {
                        let _ = events.send_blocking(Event::Message(notice.into()));
                    }
                }
                Action::Link(address, id) => {
                    let current = snapshot(&bus)?;
                    let source = current
                        .radio
                        .sources
                        .iter()
                        .find(|p| p.address == address)
                        .ok_or_else(|| anyhow::anyhow!("Source indisponible"))?;
                    let next = if route.as_ref().is_some_and(|(s, _)| s == &address) {
                        None
                    } else {
                        Some(profiles::follow(&address)?)
                    };
                    current.audio.route(&address, &id)?;
                    if next.is_some() {
                        _guard = next;
                    }
                    route = Some((address, id));
                    if source.state.is_empty() {
                        let (connection, path, tx) =
                            (bus.clone(), source.path.clone(), events.clone());
                        thread::spawn(move || {
                            if let Err(e) = bluetooth::connect(&connection, &path) {
                                let _ = tx.send_blocking(Event::Message(format!(
                                    "Connexion impossible · {e}"
                                )));
                            }
                        });
                    }
                }
                Action::Quit => unreachable!(),
            }
            Ok(())
        })();
        if let Err(e) = result {
            events.send_blocking(Event::Message(e.to_string())).ok();
        }
    }
    Ok(())
}

pub fn start() -> Result<()> {
    let (tx, rx) = mpsc::channel();
    let (events, updates) = async_channel::unbounded();
    let agent = Agent::default();
    let handler = agent.clone();
    let task = thread::spawn(move || {
        if let Err(e) = worker(handler, rx, events.clone()) {
            events.send_blocking(Event::Message(e.to_string())).ok();
        }
    });
    ui::start(tx, updates, agent, task)?;
    Ok(())
}
