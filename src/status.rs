use crate::{
    audio::{Audio, Output},
    bluetooth::Source,
};
pub fn status(source: &Source, dest: &Output, audio: &Audio) -> (String, bool) {
    if source.state.is_empty() {
        return ("Déconnecté".into(), false);
    }
    if source.state != "active" {
        return ("En attente de musique".into(), false);
    }
    let Some(s) = audio.matching(&source.address).find(|s| s.sink == dest.idx) else {
        return ("Sortie à relier".into(), false);
    };
    if s.muted || dest.muted {
        return ("Son coupé".into(), false);
    }
    if !dest.running || s.paused {
        return ("En pause".into(), false);
    }
    (format!("Lecture en cours  ·  {}", s.codec), true)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Source, Output, Audio) {
        let source = Source {
            address: "02:01".into(),
            state: "active".into(),
            ..Default::default()
        };
        let out = Output {
            id: "jack".into(),
            name: "Jack".into(),
            idx: 44,
            muted: false,
            running: true,
        };
        let audio = Audio {
            inputs: vec![crate::audio::Stream {
                name: "bluez_input.02_01.0".into(),
                idx: 1,
                sink: 44,
                muted: false,
                paused: false,
                #[cfg(feature = "server")]
                volume: None,
                codec: "SBC".into(),
            }],
            ..Default::default()
        };
        (source, out, audio)
    }
    #[test]
    fn playback_requires_correct_output() {
        let (p, mut out, a) = fixture();
        assert!(status(&p, &out, &a).1);
        out.idx = 45;
        assert!(!status(&p, &out, &a).1);
    }
    #[test]
    fn muted_or_paused_is_not_playing() {
        let (p, mut o, mut a) = fixture();
        o.muted = true;
        assert!(!status(&p, &o, &a).1);
        o.muted = false;
        a.inputs[0].paused = true;
        assert!(!status(&p, &o, &a).1);
    }
    #[test]
    fn idle_or_disconnected_is_not_playing() {
        let (mut p, o, a) = fixture();
        for state in ["idle", "pending", ""] {
            p.state = state.into();
            assert!(!status(&p, &o, &a).1);
        }
    }
}
