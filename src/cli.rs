use crate::{
    audio::{self, Audio, Output},
    bluetooth::{self, Agent, Pairing, Radio, Source},
    profiles::{self, Mode},
    status::status,
};
use anyhow::{Context, Result, bail, ensure};
use async_signal::{Signal, Signals};
use futures_lite::{StreamExt, future};
use std::{
    io::{self, IsTerminal},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use zbus::blocking::Connection;

const HELP: &str = "Sonara — routage Bluetooth A2DP vers PipeWire

Utilisation : sonara-cli COMMANDE
  sources                          Sources appairées, adresses et état
  outputs                          Sorties, index et noms techniques
  status | --diagnostic            Résumé sans identifiants
  pair                             Appairage interactif (120 secondes)
  trust SOURCE | untrust SOURCE     Confiance BlueZ pour tous les services
  connect SOURCE                   Demander la connexion A2DP
  route SOURCE SORTIE [--follow]   Déplacer le flux ou suivre la liaison
  profile list                     Afficher les favoris
  profile save SOURCE SORTIE [favorite|auto|reconnect]
  profile use SOURCE               Suivre la sortie mémorisée
  profile remove ADRESSE           Supprimer un favori
  watch                            Appliquer les profils en continu
  discover                         Rechercher les serveurs Sonara (Avahi)
  sbc on | off                     Règle SBC utilisateur (relance de WirePlumber requise)
  -h, --help                       Afficher cette aide
  -V, --version                    Afficher la version

SOURCE = adresse Bluetooth ou nom exact unique.
SORTIE = index, identifiant technique ou description exacte unique.
Sans --follow, lancez la lecture avant de router. Ctrl+C termine le suivi.
Ces commandes sont aussi disponibles avec le binaire graphique sonara.";

pub fn run(args: &[String]) -> Result<()> {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["-h" | "--help" | "help"] => println!("{HELP}"),
        ["-V" | "--version"] => println!("Sonara {}", env!("CARGO_PKG_VERSION")),
        ["status" | "--diagnostic"] => diagnostic()?,
        ["outputs"] => {
            for o in Audio::read()?.outputs {
                println!("{}\t{}\t{}", o.idx, clean(&o.id), clean(&o.name));
            }
        }
        ["sources"] => {
            for s in radio(&Connection::system()?)?.sources {
                println!(
                    "{}\t{}\t{}\t{}",
                    s.address,
                    clean(&s.name),
                    if s.state.is_empty() {
                        "déconnecté"
                    } else {
                        &s.state
                    },
                    if s.trusted {
                        "confiance"
                    } else {
                        "non approuvé"
                    }
                );
            }
        }
        ["pair"] => pair()?,
        ["discover"] => {
            for url in crate::discovery::browse()? {
                println!("{url}");
            }
        }
        ["profile", "list"] => {
            for (s, p) in profiles::load()? {
                println!("{}\t{}\t{}", clean(&s), p.mode.key(), clean(&p.output));
            }
        }
        ["profile", "remove", s] => profiles::remove(&s.to_ascii_uppercase())?,
        ["profile", "save", s, o] | ["profile", "save", s, o, _] => {
            let mode = match args.get(4).copied().unwrap_or("favorite") {
                "favorite" => Mode::Favorite,
                "auto" => Mode::Auto,
                "reconnect" => Mode::Reconnect,
                _ => bail!("Mode attendu : favorite, auto ou reconnect"),
            };
            let devices = radio(&Connection::system()?)?;
            let a = Audio::read()?;
            profiles::save(
                &source(&devices, s)?.address,
                &output(&a, o)?.id,
                mode,
                &devices,
                &a,
            )?;
            println!("Profil enregistré · {}", mode.key());
        }
        ["profile", "use", s] => {
            let devices = radio(&Connection::system()?)?;
            let addr = &source(&devices, s)?.address;
            let list = profiles::load()?;
            let profile = list.get(addr).context("Profil introuvable")?;
            route(addr, &profile.output, true, true)?;
        }
        ["watch"] => {
            let bus = Connection::system()?;
            let mut automation = profiles::Automation::default();
            let mut previous = String::new();
            loop {
                let result = (|| {
                    automation.tick(
                        &bus,
                        &radio(&bus)?,
                        &Audio::read()?,
                        &profiles::load()?,
                        None,
                    )
                })();
                let msg = result.map_or_else(
                    |e| e.to_string(),
                    |_| "Surveillance des profils · Ctrl+C pour arrêter".to_string(),
                );
                if previous != msg {
                    eprintln!("{msg}");
                    previous = msg;
                }
                thread::sleep(Duration::from_secs(1));
            }
        }
        [op @ ("trust" | "untrust" | "connect"), id] => {
            let bus = Connection::system()?;
            let devices = radio(&bus)?;
            let s = source(&devices, id)?;
            if *op == "connect" {
                connect(&bus, &devices, s)?;
                println!("Connexion A2DP demandée à {}.", clean(&s.name));
            } else {
                let yes = *op == "trust";
                bluetooth::trust(&bus, &s.path, yes)?;
                println!(
                    "Confiance BlueZ pour tous les services de {} = {yes}",
                    clean(&s.name)
                );
            }
        }
        ["route", s, o] => route(s, o, false, false)?,
        ["route", s, o, "--follow"] => route(s, o, true, false)?,
        ["sbc", mode @ ("on" | "off")] => {
            let enabled = *mode == "on";
            if let Some(notice) = audio::sbc(enabled)? {
                eprintln!("{notice}");
            }
            println!("Règle SBC de Sonara = {enabled}");
        }
        _ => bail!("Commande ou arguments invalides. Utilisez --help."),
    }
    Ok(())
}

// Bluetooth names are supplied by remote devices and may contain terminal controls.
fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

fn radio(bus: &Connection) -> Result<Radio> {
    bluetooth::read(bus).context("Vérifiez le service Bluetooth et l’adaptateur")
}

fn diagnostic() -> Result<()> {
    let devices = radio(&Connection::system()?)?;
    let audio = Audio::read()?;
    println!(
        "A2DP disponible = {}\nSources Bluetooth = {}\nSorties = {}\nFlux Bluetooth = {}",
        devices.ready,
        devices.sources.len(),
        audio.outputs.len(),
        audio.inputs.len()
    );
    for s in &devices.sources {
        for o in &audio.outputs {
            if audio.matching(&s.address).any(|i| i.sink == o.idx) {
                println!("{}", status(s, o, &audio).0);
            }
        }
    }
    Ok(())
}

fn unique<'a, T>(mut candidates: impl Iterator<Item = &'a T>, kind: &str) -> Result<&'a T> {
    let item = candidates
        .next()
        .with_context(|| format!("{kind} introuvable"))?;
    ensure!(
        candidates.next().is_none(),
        "{kind} ambiguë. Utilisez l’identifiant technique."
    );
    Ok(item)
}
fn source<'a>(devices: &'a Radio, id: &str) -> Result<&'a Source> {
    if let Some(s) = devices
        .sources
        .iter()
        .find(|s| s.address.eq_ignore_ascii_case(id))
    {
        return Ok(s);
    }
    unique(devices.sources.iter().filter(|s| s.name == id), "Source")
}
fn output<'a>(a: &'a Audio, id: &str) -> Result<&'a Output> {
    if let Some(o) = a
        .outputs
        .iter()
        .find(|o| o.id == id || Some(o.idx) == id.parse().ok())
    {
        return Ok(o);
    }
    unique(a.outputs.iter().filter(|o| o.name == id), "Sortie")
}

fn connect(bus: &Connection, devices: &Radio, s: &Source) -> Result<()> {
    ensure!(
        devices.ready,
        "Réception A2DP indisponible. Vérifiez BlueZ et WirePlumber."
    );
    if s.state.is_empty() {
        bluetooth::connect(bus, &s.path)?;
    }
    Ok(())
}

fn route(src: &str, dest: &str, follow: bool, exact: bool) -> Result<()> {
    let bus = Connection::system()?;
    let devices = radio(&bus)?;
    let s = source(&devices, src)?;
    let audio = Audio::read()?;
    // Resolve transient indexes only once. Never route to another device reusing one.
    let id = if exact {
        audio
            .outputs
            .iter()
            .find(|o| o.id == dest)
            .context("Sortie favorite absente")?
            .id
            .clone()
    } else {
        output(&audio, dest)?.id.clone()
    };
    let _guard = profiles::follow(&s.address)?;
    if !follow {
        ensure!(
            audio.matching(&s.address).next().is_some(),
            "Aucun flux. Lancez la lecture ou utilisez --follow."
        );
        audio.route(&s.address, &id)?;
        // PipeWire may publish the destination after pactl returns.
        for _ in 0..10 {
            if on_target(&Audio::read()?, &s.address, &id) {
                println!("Flux relié à {}", clean(&id));
                return Ok(());
            }
            thread::sleep(Duration::from_millis(100));
        }
        bail!("Impossible de confirmer le routage.");
    }
    connect(&bus, &devices, s)?;
    eprintln!(
        "Suivi de {} vers {}. Ctrl+C pour arrêter.",
        clean(&s.name),
        clean(&id)
    );
    let mut previous = String::new();
    loop {
        let current = Audio::read()?;
        let msg = if !current.outputs.iter().any(|o| o.id == id) {
            "Sortie indisponible, en attente"
        } else if current.matching(&s.address).next().is_none() {
            "En attente du flux audio"
        } else if on_target(&current, &s.address, &id) {
            "Flux relié"
        } else {
            current.route(&s.address, &id)?;
            "Routage demandé"
        };
        if msg != previous {
            println!("{msg}");
            previous = msg.to_owned();
        }
        thread::sleep(Duration::from_secs(1));
    }
}

fn on_target(audio: &Audio, address: &str, id: &str) -> bool {
    let Some(dest) = audio.outputs.iter().find(|o| o.id == id) else {
        return false;
    };
    let mut streams = audio.matching(address).peekable();
    streams.peek().is_some() && streams.all(|i| i.sink == dest.idx)
}

// Keep the Pairing guard alive during confirmation and drop it on cancellation.
fn pair() -> Result<()> {
    ensure!(
        io::stdin().is_terminal(),
        "L’association exige un terminal interactif (SSH avec -t)."
    );
    let mut signals = Signals::new([Signal::Int, Signal::Term, Signal::Hup])?;
    let bus = Connection::system()?;
    let agent = Agent::default();
    bluetooth::register(&bus, agent.clone())?;
    let guard = Pairing::start(&bus, &agent)?;
    let host = radio(&bus)?.host;
    eprintln!(
        "Sélectionnez « {} » sur la source dans les 120 secondes. Ctrl+C pour annuler.",
        clean(&host)
    );
    let (tx, rx) = mpsc::channel();
    let mut waiting = None;
    let mut confirmed = None;
    while Instant::now() < guard.end {
        if future::block_on(future::poll_once(signals.next())).is_some() {
            bail!("Association annulée");
        }
        if let Some(ref path) = confirmed {
            if let Some(s) = radio(&bus)?.sources.iter().find(|s| &s.path == path) {
                println!("Source appairée : {}", clean(&s.name));
                return Ok(());
            }
        } else if let Some(p) = agent.prompt() {
            if waiting.is_none() {
                eprintln!(
                    "{} · Code {:06}. Identique sur les deux appareils ? Tapez oui puis Entrée pour confirmer.",
                    p.device, p.code
                );
                let writer = tx.clone();
                thread::spawn(move || {
                    let mut line = String::new();
                    let ok = io::stdin().read_line(&mut line).is_ok()
                        && line.trim().eq_ignore_ascii_case("oui");
                    let _ = writer.send(ok);
                });
                waiting = Some(p.reply.clone());
            }
            ensure!(
                waiting
                    .as_ref()
                    .is_some_and(|sender| sender.same_channel(&p.reply)),
                "Demande remplacée."
            );
            if let Ok(yes) = rx.try_recv() {
                p.reply
                    .try_send(yes)
                    .map_err(|_| anyhow::anyhow!("Code expiré"))?;
                ensure!(yes, "Association refusée.");
                confirmed = Some(p.device);
                eprintln!("Confirmez aussi sur la source.");
            }
        } else if waiting.is_some() {
            bail!("Demande annulée ou code expiré.");
        }
        thread::sleep(Duration::from_millis(200));
    }
    bail!("Délai expiré. Vérifiez la liste des sources avec sources.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Stream;
    #[test]
    fn ambiguous_sources_require_address() {
        let mut r = Radio::default();
        for address in ["AA:01", "AB:02"] {
            r.sources.push(Source {
                address: address.into(),
                name: "Tablette".into(),
                ..Default::default()
            });
        }
        assert!(source(&r, "Tablette").is_err());
        assert_eq!(source(&r, "ab:02").unwrap().address, "AB:02");
        assert!(source(&r, "absente").is_err());
    }
    fn audio_fixture() -> Audio {
        let out = |idx, id: &str| Output {
            idx,
            id: id.into(),
            name: "USB".into(),
            muted: false,
            running: true,
        };
        Audio {
            outputs: vec![out(10, "usb_a"), out(11, "usb_b")],
            inputs: vec![],
        }
    }
    #[test]
    fn output_keys_are_explicit() {
        let audio = audio_fixture();
        assert_eq!(output(&audio, "10").unwrap().id, "usb_a");
        assert_eq!(output(&audio, "usb_b").unwrap().idx, 11);
        assert!(output(&audio, "USB").is_err());
        assert!(output(&audio, "12").is_err());
    }
    #[test]
    fn never_confirm_missing_partial_or_replaced_routes() {
        let mut a = audio_fixture();
        let stream = |idx, sink| Stream {
            name: format!("bluez_input.AA_01.{idx}"),
            idx,
            sink,
            muted: false,
            paused: false,
            #[cfg(feature = "server")]
            volume: None,
            codec: "SBC".into(),
        };
        assert!(!on_target(&a, "AA:01", "usb_a"));
        a.inputs.push(stream(1, 10));
        assert!(on_target(&a, "AA:01", "usb_a"));
        assert!(!on_target(&a, "AA:02", "usb_a"));
        a.inputs.push(stream(2, 11));
        assert!(!on_target(&a, "AA:01", "usb_a"));
        a.inputs.pop();
        a.outputs[0].id = "replacement".into();
        assert!(!on_target(&a, "AA:01", "usb_a"));
    }
    #[test]
    fn malformed_commands_fail_before_accessing_services() {
        for args in [
            vec!["route"],
            vec!["route", "a", "b", "--typo"],
            vec!["sbc", "yes"],
            vec!["pair", "--yes"],
        ] {
            assert!(run(&args.into_iter().map(String::from).collect::<Vec<_>>()).is_err());
        }
        assert_eq!(clean("abc\x1b\n\t123"), "abc123");
    }
}
