//! Shared, per-user preferences. A single worker owns automatic actions.
use crate::{
    audio::Audio,
    bluetooth::{self, Radio},
};
use anyhow::{Context, Result, ensure};
use futures_lite::{StreamExt, future};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use zbus::blocking::{Connection, MessageIterator};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Favorite,
    Auto,
    Reconnect,
}
impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Self::Favorite => "favorite",
            Self::Auto => "auto",
            Self::Reconnect => "reconnect",
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub output: String,
    pub mode: Mode,
}
pub type Profiles = BTreeMap<String, Profile>;
fn directory() -> Result<PathBuf> {
    Ok(std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .context("Dossier de configuration introuvable")?
        .join("sonara"))
}
fn read(dir: &Path) -> Result<Profiles> {
    match fs::read(dir.join("profiles.json")) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).context("Fichier profiles.json invalide")?),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Profiles::new()),
        Err(e) => Err(e.into()),
    }
}
pub fn load() -> Result<Profiles> {
    read(&directory()?)
}
fn lock(dir: &Path, name: &str) -> Result<File> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    Ok(OpenOptions::new()
        .create(true)
        .truncate(false)
        .mode(0o600)
        .write(true)
        .open(dir.join(name))?)
}
fn edit(dir: &Path, source: &str, profile: Option<Profile>) -> Result<()> {
    let guard = lock(dir, "profiles.lock")?;
    guard.lock()?;
    let mut list = read(dir)?;
    if let Some(p) = profile {
        list.insert(source.to_owned(), p);
    } else {
        ensure!(list.remove(source).is_some(), "Profil introuvable");
    }
    let temp = dir.join(format!(".profiles-{}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    let result = (|| -> Result<()> {
        file.write_all(&serde_json::to_vec_pretty(&list)?)?;
        file.sync_all()?;
        fs::rename(&temp, dir.join("profiles.json"))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
pub fn save(source: &str, output: &str, mode: Mode, radio: &Radio, audio: &Audio) -> Result<()> {
    ensure!(
        radio.sources.iter().any(|s| s.address == source),
        "Source inconnue"
    );
    ensure!(
        audio.outputs.iter().any(|o| o.id == output),
        "Sortie inconnue"
    );
    edit(
        &directory()?,
        source,
        Some(Profile {
            output: output.into(),
            mode,
        }),
    )
}
pub fn remove(source: &str) -> Result<()> {
    edit(&directory()?, source, None)
}

// Manual followers keep this lock. The automatic worker only takes it for a move.
fn route_lock(source: &str) -> Result<File> {
    ensure!(
        source.chars().all(|c| c.is_ascii_hexdigit() || c == ':'),
        "Adresse invalide"
    );
    lock(&directory()?, &format!("route-{source}.lock"))
}
pub fn follow(source: &str) -> Result<File> {
    let f = route_lock(source)?;
    f.try_lock()
        .context("Suivi déjà actif dans une autre instance")?;
    Ok(f)
}
#[cfg(feature = "server")]
pub fn cancel(source: &str) -> Result<()> {
    route_lock(source)?.set_modified(std::time::SystemTime::now())?;
    Ok(())
}
const DELAYS: [u64; 3] = [5, 15, 45];
#[derive(Default)]
struct Retry {
    stamp: Option<std::time::SystemTime>,
    armed: bool,
    just_lost: bool,
    next: Option<Instant>,
    attempts: usize,
}
impl Retry {
    fn signal(&mut self, reason: &str, now: Instant) {
        if reason != "org.bluez.Reason.Timeout" {
            *self = Self::default();
        } else if self.armed && self.next.is_none() && self.attempts == 0 {
            self.armed = false;
            self.just_lost = true;
            self.next = Some(now + Duration::from_secs(DELAYS[0]));
        }
    }
    fn due(&mut self, connected: bool, now: Instant) -> bool {
        // The snapshot may precede the signal by a few milliseconds.
        if std::mem::take(&mut self.just_lost) && connected && self.next.is_some_and(|t| t > now) {
            return false;
        }
        if connected {
            *self = Self {
                armed: true,
                stamp: self.stamp,
                ..Default::default()
            };
            return false;
        }
        if self.next.is_none_or(|t| t > now) {
            return false;
        }
        self.attempts += 1;
        self.next = DELAYS
            .get(self.attempts)
            .map(|d| now + Duration::from_secs(*d));
        true
    }
}
#[derive(Default)]
pub struct Automation {
    owner: Option<File>,
    connecting: BTreeMap<String, std::thread::JoinHandle<()>>,
    signals: Option<zbus::MessageStream>,
    retries: BTreeMap<String, Retry>,
}
impl Automation {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn tick(
        &mut self,
        bus: &Connection,
        radio: &Radio,
        audio: &Audio,
        list: &Profiles,
        manual: Option<&str>,
    ) -> Result<()> {
        if !radio.ready || !list.values().any(|p| p.mode != Mode::Favorite) {
            self.reset();
            return Ok(());
        }
        if self.owner.is_none() {
            let guard = lock(&directory()?, "automation.lock")?;
            match guard.try_lock() {
                Ok(()) => self.owner = Some(guard),
                Err(std::fs::TryLockError::WouldBlock) => return Ok(()),
                Err(e) => return Err(e.into()),
            }
        }
        let reconnect = |path: &str| {
            radio.sources.iter().any(|s| {
                s.path == path
                    && list
                        .get(&s.address)
                        .is_some_and(|p| p.mode == Mode::Reconnect)
            })
        };
        self.retries.retain(|path, _| reconnect(path));
        self.connecting.retain(|_, task| !task.is_finished());
        let now = Instant::now();
        if list.values().any(|p| p.mode == Mode::Reconnect) {
            if self.signals.is_none() {
                let rule = "type='signal',sender='org.bluez',interface='org.bluez.Device1',member='Disconnected'";
                self.signals =
                    Some(MessageIterator::for_match_rule(rule, bus, Some(64))?.into_inner());
            }
            let stream = self.signals.as_mut().unwrap();
            while let Some(Some(msg)) = future::block_on(future::poll_once(stream.next())) {
                let msg = msg?;
                if let Some(path) = msg.header().path()
                    && let Some(retry) = self.retries.get_mut(path.as_str())
                    && let Ok((reason, _)) = msg.body().deserialize::<(String, String)>()
                {
                    retry.signal(&reason, now);
                }
            }
        } else {
            self.signals = None;
        }
        let mut error = None;
        for s in &radio.sources {
            let Some(p) = list.get(&s.address) else {
                continue;
            };
            if p.mode == Mode::Favorite {
                continue;
            }
            if !audio.outputs.iter().any(|o| o.id == p.output) {
                self.retries.remove(&s.path);
                error = Some(anyhow::anyhow!("Sortie favorite absente"));
                continue;
            }
            let guard = route_lock(&s.address)?;
            let stamp = guard.metadata()?.modified()?;
            let retry = self.retries.entry(s.path.clone()).or_default();
            if retry.stamp != Some(stamp) {
                *retry = Retry {
                    stamp: Some(stamp),
                    ..Default::default()
                };
            }
            if p.mode == Mode::Reconnect
                && !self.connecting.contains_key(&s.path)
                && retry.due(!s.state.is_empty(), now)
            {
                let (bus, path) = (bus.clone(), s.path.clone());
                self.connecting.insert(
                    path.clone(),
                    std::thread::spawn(move || {
                        if let Err(e) = bluetooth::connect(&bus, &path) {
                            eprintln!("Reconnexion Bluetooth · {e}");
                        }
                    }),
                );
            }
            if manual != Some(s.address.as_str())
                && !s.state.is_empty()
                && guard.try_lock().is_ok()
                && let Err(e) = audio.route(&s.address, &p.output)
            {
                error = Some(e);
            }
        }
        error.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_retries_only_after_timeout() {
        let mut r = Retry::default();
        let now = Instant::now();
        let at = |s| now + Duration::from_secs(s);
        r.signal("org.bluez.Reason.Timeout", now);
        assert!(!r.due(false, at(100)));
        assert!(!r.due(true, now));
        r.signal("org.bluez.Reason.Timeout", now);
        for t in 0..=120 {
            assert_eq!(r.due(false, at(t)), [5, 20, 65].contains(&t));
        }
        r.signal("org.bluez.Reason.Timeout", at(130));
        assert!(!r.due(false, at(150)));
        r.due(true, at(160));
        r.signal("org.bluez.Reason.Timeout", at(161));
        assert!(r.due(false, at(166)));
    }
    #[test]
    fn intentional_disconnect_and_recovery_cancel_backoff() {
        let now = Instant::now();
        for reason in [
            "org.bluez.Reason.Local",
            "org.bluez.Reason.Remote",
            "org.bluez.Reason.Unknown",
        ] {
            let mut r = Retry::default();
            r.due(true, now);
            r.signal("org.bluez.Reason.Timeout", now);
            r.signal(reason, now);
            assert!(!r.due(false, now + Duration::from_secs(60)));
        }
        let mut r = Retry::default();
        r.due(true, now);
        r.signal("org.bluez.Reason.Timeout", now);
        assert!(!r.due(true, now + Duration::from_secs(5)));
        assert!(!r.due(false, now + Duration::from_secs(25)));
    }
    #[test]
    fn private_atomic_profiles() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("sonara-profiles-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let p = Profile {
            output: "stable-usb".into(),
            mode: Mode::Auto,
        };
        edit(&dir, "AA", Some(p.clone()))?;
        assert_eq!(read(&dir)?["AA"], p);
        let path = dir.join("profiles.json");
        assert_eq!(path.metadata()?.permissions().mode() & 0o777, 0o600);
        edit(&dir, "AA", None)?;
        assert!(read(&dir)?.is_empty());
        fs::write(&path, "invalid")?;
        assert!(edit(&dir, "AA", Some(p)).is_err());
        assert_eq!(fs::read_to_string(path)?, "invalid");
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
