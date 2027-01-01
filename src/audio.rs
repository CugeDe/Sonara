use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::{fs, io::Write, path::Path, process::Command};

#[derive(Clone, Debug)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub idx: u64,
    pub muted: bool,
    pub running: bool,
}
#[derive(Clone, Debug)]
pub struct Stream {
    pub name: String,
    pub idx: u64,
    pub sink: u64,
    pub muted: bool,
    pub paused: bool,
    pub codec: String,
    #[cfg(feature = "server")]
    pub volume: Option<u32>,
}
#[derive(Default, Debug, Clone)]
pub struct Audio {
    pub outputs: Vec<Output>,
    pub inputs: Vec<Stream>,
}
pub fn run(program: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .with_context(|| format!("Impossible de lancer {program}"))?;
    if !output.status.success() {
        bail!(
            "{program} · {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}
fn list(kind: &str) -> Result<Vec<Value>> {
    Ok(serde_json::from_str(&run(
        "pactl",
        &["-f", "json", "list", kind],
    )?)?)
}
fn output_list(sinks: &[Value], default: &str) -> Vec<Output> {
    let mut outputs: Vec<_> = sinks
        .iter()
        .filter_map(|s| {
            let id = s["name"].as_str()?;
            if id == "auto_null" {
                return None;
            }
            Some(Output {
                id: id.into(),
                name: s["description"].as_str().unwrap_or(id).to_owned(),
                idx: s["index"].as_u64()?,
                muted: s["mute"] == true,
                running: s["state"] == "RUNNING",
            })
        })
        .collect();
    outputs.sort_by_key(|s| (s.id != default, s.idx));
    outputs
}
impl Audio {
    pub fn read() -> Result<Self> {
        let default = run("pactl", &["get-default-sink"])?;
        let outputs = output_list(&list("sinks")?, &default);
        let inputs = list("sink-inputs")?
            .iter()
            .filter_map(|i| {
                let p = &i["properties"];
                let name = p["node.name"].as_str()?;
                if !name.starts_with("bluez_input.") {
                    return None;
                }
                Some(Stream {
                    name: name.to_string(),
                    idx: i["index"].as_u64()?,
                    sink: i["sink"].as_u64()?,
                    muted: i["mute"] == true,
                    paused: i["corked"] == true,
                    #[cfg(feature = "server")]
                    volume: i["volume"]
                        .as_object()
                        .and_then(|v| v.values().filter_map(|ch| ch["value"].as_u64()).max())
                        .map(|v| ((v.min(65536 * 8) * 100 + 32768) / 65536) as u32),
                    codec: p["api.bluez5.codec"]
                        .as_str()
                        .unwrap_or("A2DP")
                        .to_uppercase(),
                })
            })
            .collect();
        Ok(Self { outputs, inputs })
    }
    pub fn matching(&self, address: &str) -> impl Iterator<Item = &Stream> {
        let prefix = format!("bluez_input.{}.", address.replace(':', "_"));
        self.inputs
            .iter()
            .filter(move |s| s.name.starts_with(&prefix))
    }
    pub fn route(&self, address: &str, dest: &str) -> Result<()> {
        let target = self
            .outputs
            .iter()
            .find(|o| o.id == dest)
            .context("Sortie indisponible")?;
        for stream in self.matching(address).filter(|s| s.sink != target.idx) {
            run("pactl", &["move-sink-input", &stream.idx.to_string(), dest])?;
        }
        Ok(())
    }
}

const RULE: &str = "monitor.bluez.properties = { bluez5.codecs = [ sbc ] }\n";
pub fn config() -> Result<std::path::PathBuf> {
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|p| !p.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))
        .context("Dossier de configuration introuvable")?;
    Ok(root.join("wireplumber/wireplumber.conf.d/90-sonara.conf"))
}
pub fn rule(path: &Path, enable: bool) -> Result<()> {
    if enable {
        fs::create_dir_all(path.parent().context("Chemin invalide")?)?;
        fs::File::create_new(path)?.write_all(RULE.as_bytes())?;
    } else {
        if fs::read_to_string(path)? != RULE {
            bail!("Configuration personnalisée conservée")
        }
        fs::remove_file(path)?;
    }
    Ok(())
}
pub const RELOAD_NOTICE: &str = "Configuration enregistrée. Redémarrez WirePlumber dans votre session pour appliquer le changement.";

pub fn sbc(enable: bool) -> Result<Option<&'static str>> {
    let path = config()?;
    if path.try_exists()? == enable {
        if enable && fs::read_to_string(&path)? != RULE {
            bail!("Configuration personnalisée conservée");
        }
        return Ok(None);
    }
    rule(&path, enable)?;
    // Only restart a service already managed by this user's systemd instance.
    if run(
        "systemctl",
        &["--user", "is-active", "--quiet", "wireplumber.service"],
    )
    .is_err()
    {
        return Ok(Some(RELOAD_NOTICE));
    }
    if let Err(e) = run("systemctl", &["--user", "restart", "wireplumber.service"]) {
        rule(&path, !enable)?;
        return Err(e);
    }
    Ok(None)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn available_outputs_include_bluetooth_and_prefer_system_default() {
        let sinks = serde_json::json!([
          {"name":"alsa_output.Headphones","index":8,"description":"Casque filaire"},
          {"name":"bluez_output.02_01.1","index":3,"description":"Enceinte Bluetooth"},
          {"name":"auto_null","index":4},
          {"name":"alsa_output.hdmi","index":6},
          {"name":"alsa_output.usb","index":9}
        ]);
        let items = output_list(sinks.as_array().unwrap(), "alsa_output.usb");
        assert_eq!(
            items.iter().map(|o| o.idx).collect::<Vec<_>>(),
            [9, 3, 6, 8]
        );
        assert_eq!(items[1].name, "Enceinte Bluetooth");
    }
    #[test]
    fn scoped() {
        let input = |name: &str| Stream {
            name: name.into(),
            idx: 1,
            sink: 1,
            muted: false,
            paused: false,
            #[cfg(feature = "server")]
            volume: None,
            codec: String::new(),
        };
        let a = Audio {
            inputs: vec![
                input("bluez_input.02_01.0"),
                input("bluez_input.02_012.0"),
                input("firefox"),
            ],
            ..Default::default()
        };
        assert_eq!(a.matching("02:01").count(), 1);
        assert!(a.route("02:01", "missing").is_err());
    }
    #[test]
    fn reversible() {
        let path = std::env::temp_dir().join(format!("sonara-test-{}", std::process::id()));
        rule(&path, true).unwrap();
        assert!(rule(&path, true).is_err());
        rule(&path, false).unwrap();
        assert!(!path.exists());
        fs::File::create_new(&path)
            .unwrap()
            .write_all(b"custom")
            .unwrap();
        assert!(rule(&path, false).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "custom");
        fs::remove_file(path).unwrap();
    }
}
