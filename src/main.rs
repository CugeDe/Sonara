mod audio;
mod bluetooth;
mod ui;
use anyhow::Result;
use audio::Audio;
use bluetooth::{Agent, Pairing, Radio};
use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use zbus::blocking::Connection;

#[derive(Default)]
struct State {
    radio: Radio,
    audio: Audio,
    pairing: u64,
    sbc: bool,
    route: Option<(String, String)>,
    error: String,
}
enum Action {
    Pair,
    Stop,
    Trust(String, bool),
    Link(String, String),
    Sbc(bool),
    Unlink,
    Quit,
}
enum Event {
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
                Action::Pair => {
                    if pairing.is_none() {
                        pairing = Some(Pairing::start(&bus, &agent)?);
                    }
                }
                Action::Stop => pairing = None,
                Action::Unlink => route = None,
                Action::Trust(path, yes) => bluetooth::trust(&bus, &path, yes)?,
                Action::Sbc(enable) => audio::sbc(enable)?,
                Action::Link(address, id) => {
                    let current = snapshot(&bus)?;
                    let source = current
                        .radio
                        .sources
                        .iter()
                        .find(|p| p.address == address)
                        .ok_or_else(|| anyhow::anyhow!("Source indisponible"))?;
                    current.audio.route(&address, &id)?;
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

fn main() -> Result<()> {
    if std::env::args().any(|s| s == "--diagnostic") {
        let state = snapshot(&Connection::system()?)?;
        println!(
            "A2DP disponible = {}\nSources Bluetooth = {}\nSorties = {}\nFlux Bluetooth = {}",
            state.radio.ready,
            state.radio.sources.len(),
            state.audio.outputs.len(),
            state.audio.inputs.len()
        );
        for source in &state.radio.sources {
            for output in &state.audio.outputs {
                if state
                    .audio
                    .matching(&source.address)
                    .any(|s| s.sink == output.idx)
                {
                    println!("{}", ui::status(source, output, &state.audio).0);
                }
            }
        }
        return Ok(());
    }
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
