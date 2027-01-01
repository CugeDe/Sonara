use super::*;
use audio::Output;
use bluetooth::Source;
use eframe::egui::{
    self, Align, Button, Color32 as Color, Frame, Layout, RichText as Text, Stroke, Ui, Vec2, vec2,
};
const MINT: Color = Color::from_rgb(103, 229, 191);
const DIM: Color = Color::from_rgb(164, 184, 204);
const BG: Color = Color::from_rgb(13, 21, 32);
const CARD: Color = Color::from_rgb(24, 36, 51);
const BORDER: Color = Color::from_rgb(47, 65, 84);
const LIGHT: Color = Color::from_rgb(239, 246, 252);
const WARN: Color = Color::from_rgb(255, 191, 136);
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

enum Confirm {
    Trust(String, bool, String),
    Sbc(bool),
}
struct View {
    state: State,
    tx: mpsc::Sender<Action>,
    agent: Agent,
    source: String,
    out: String,
    notice: String,
    confirm: Option<Confirm>,
    updates: async_channel::Receiver<Event>,
}
fn card() -> Frame {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1_f32, BORDER))
        .corner_radius(14)
        .inner_margin(16)
}
fn button(label: impl Into<String>, primary: bool) -> Button<'static> {
    Button::new(
        Text::new(label.into())
            .size(14.)
            .strong()
            .color(if primary { BG } else { LIGHT }),
    )
    .corner_radius(8)
    .fill(if primary { MINT } else { BORDER })
    .min_size(vec2(0., 32.))
}
fn right(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), body);
}
fn logo(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(35.), egui::Sense::hover());
    for (i, h) in [7., 18., 29., 14., 21., 9.].iter().enumerate() {
        let c = r.center() + vec2((i as f32 - 2.5) * 5.7, 0.);
        ui.painter().line_segment(
            [c - vec2(0., h / 2.), c + vec2(0., h / 2.)],
            Stroke::new(3.6_f32, MINT),
        );
        ui.painter().circle_filled(c - vec2(0., h / 2.), 1.8, MINT);
        ui.painter().circle_filled(c + vec2(0., h / 2.), 1.8, MINT);
    }
}
fn setup(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(LIGHT);
    visuals.window_fill = CARD;
    visuals.panel_fill = BG;
    visuals.widgets.inactive.bg_fill = BG;
    visuals.widgets.inactive.weak_bg_fill = BG;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1_f32, BORDER);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1_f32, MINT);
    visuals.widgets.hovered.weak_bg_fill = BORDER;
    visuals.selection.bg_fill = Color::from_rgb(34, 80, 74);
    visuals.selection.stroke = Stroke::new(1_f32, MINT);
    ctx.set_visuals(visuals);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(9., 10.);
        s.spacing.button_padding = vec2(12., 6.);
        s.spacing.interact_size.y = 30.;
        s.text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(14.));
        s.text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(15.));
    });
}
impl View {
    fn send(&mut self, action: Action) {
        self.notice.clear();
        if self.tx.send(action).is_err() {
            self.notice = "Service arrêté".into();
        }
    }
    fn receive(&mut self, event: Event) {
        match event {
            Event::Message(s) => self.notice = s,
            Event::State(state) => {
                self.state = *state;
                if let Some(p) = self.state.radio.sources.first()
                    && !self
                        .state
                        .radio
                        .sources
                        .iter()
                        .any(|p| p.address == self.source)
                {
                    self.source = p.address.clone()
                }
                if let Some(o) = self.state.audio.outputs.first()
                    && !self.state.audio.outputs.iter().any(|o| o.id == self.out)
                {
                    self.out = o.id.clone()
                }
            }
        }
    }
    fn accept(&mut self) {
        match self.confirm.take() {
            Some(Confirm::Trust(path, yes, _)) => self.send(Action::Trust(path, yes)),
            Some(Confirm::Sbc(enable)) => self.send(Action::Sbc(enable)),
            None => {}
        }
    }
}
impl View {
    fn content(&mut self, ui: &mut Ui) {
        let radio = &self.state.radio;
        let audio = &self.state.audio;
        let mut action = None;
        ui.horizontal(|ui| {
            logo(ui);
            ui.label(Text::new("Sonara").size(26.).strong());
            right(ui, |ui| {
                ui.label(
                    Text::new(if radio.ready {
                        "A2DP prêt"
                    } else {
                        "A2DP inactif"
                    })
                    .color(if radio.ready { MINT } else { DIM }),
                );
                ui.label(Text::new(&radio.host).color(DIM));
            });
        });
        ui.add_space(4.);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(Text::new("Source Bluetooth").size(17.).strong());
                right(ui, |ui| {
                    if self.state.pairing > 0 {
                        if ui
                            .add(button(
                                format!("Arrêter  ·  {} s", self.state.pairing),
                                false,
                            ))
                            .clicked()
                        {
                            action = Some(Action::Stop);
                        }
                    } else if ui.add(button("+  Associer", false)).clicked() {
                        action = Some(Action::Pair);
                    }
                });
            });
            if self.state.pairing > 0 {
                ui.colored_label(
                    MINT,
                    format!(
                        "Choisissez « {} » sur l’appareil, puis comparez les codes.",
                        radio.host
                    ),
                );
            }
            if radio.sources.is_empty() {
                ui.colored_label(DIM, "Associez un appareil qui émet du son en Bluetooth.");
                return;
            }
            let label = radio
                .sources
                .iter()
                .find(|p| p.address == self.source)
                .map(|p| p.name.as_str())
                .unwrap_or("Choisir une source");
            egui::ComboBox::from_id_salt("sources")
                .width(ui.available_width())
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for p in &radio.sources {
                        if ui
                            .selectable_value(&mut self.source, p.address.clone(), &p.name)
                            .changed()
                        {
                            self.notice.clear();
                        }
                    }
                });
            if let Some(p) = radio.sources.iter().find(|p| p.address == self.source) {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        if p.state.is_empty() { DIM } else { MINT },
                        if p.state.is_empty() {
                            "Appairé"
                        } else {
                            "Connecté"
                        },
                    );
                    if p.trusted {
                        ui.colored_label(DIM, "·  Appareil de confiance");
                    }
                    right(ui, |ui| {
                        if ui
                            .add(button(
                                if p.trusted {
                                    "Révoquer…"
                                } else {
                                    "Autoriser…"
                                },
                                false,
                            ))
                            .clicked()
                        {
                            self.confirm = Some(Confirm::Trust(
                                p.path.clone(),
                                !p.trusted,
                                format!("{} ({})", p.name, p.address),
                            ));
                        }
                    });
                });
            }
        });
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(Text::new("Sortie audio").size(17.).strong());
            let label = audio
                .outputs
                .iter()
                .find(|o| o.id == self.out)
                .map(|o| o.name.as_str())
                .unwrap_or("Aucune sortie disponible");
            egui::ComboBox::from_id_salt("outputs")
                .width(ui.available_width())
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for o in &audio.outputs {
                        if ui
                            .selectable_value(&mut self.out, o.id.clone(), &o.name)
                            .changed()
                        {
                            self.notice.clear();
                        }
                    }
                });
            let source = radio.sources.iter().find(|p| p.address == self.source);
            let output = audio.outputs.iter().find(|o| o.id == self.out);
            let (summary, playing) = match (source, output) {
                (Some(p), Some(o)) => status(p, o, audio),
                (None, _) => ("Aucune source".into(), false),
                (_, None) => ("Branchez vos enceintes".into(), false),
            };
            let linked = self
                .state
                .route
                .as_ref()
                .is_some_and(|(address, id)| *address == self.source && *id == self.out);
            let follow = linked && source.is_some_and(|p| !p.state.is_empty());
            ui.horizontal(|ui| {
                ui.colored_label(if playing { MINT } else { DIM }, summary);
                right(ui, |ui| {
                    let title = if follow {
                        "Arrêter le suivi"
                    } else if linked {
                        "Reconnecter"
                    } else {
                        "Relier"
                    };
                    if ui
                        .add_enabled(
                            source.is_some() && output.is_some() && radio.ready,
                            button(title, !follow),
                        )
                        .clicked()
                    {
                        action = Some(if follow {
                            Action::Unlink
                        } else {
                            Action::Link(self.source.clone(), self.out.clone())
                        });
                    }
                });
            });
            if follow && !playing {
                ui.colored_label(DIM, "Lancez la musique depuis la source.");
            }
        });
        ui.horizontal(|ui| {
            ui.colored_label(DIM, "Compatibilité audio");
            right(ui, |ui| {
                if ui
                    .add(button(
                        if self.state.sbc {
                            "Retirer la règle SBC…"
                        } else {
                            "Forcer SBC…"
                        },
                        false,
                    ))
                    .clicked()
                {
                    self.confirm = Some(Confirm::Sbc(!self.state.sbc));
                }
            });
        });
        if let Some(a) = action {
            self.send(a);
        }
        if !self.state.error.is_empty() {
            ui.colored_label(WARN, &self.state.error);
        }
        if !self.notice.is_empty() {
            ui.colored_label(WARN, &self.notice);
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(p) = self.agent.prompt() {
            let modal = egui::Modal::new(egui::Id::new("pin")).show(ctx, |ui| {
                ui.set_width(300.);
                ui.heading("Vérifiez le code");
                let addr = p
                    .device
                    .rsplit("dev_")
                    .next()
                    .unwrap_or("")
                    .replace('_', ":");
                ui.label(format!("L’appareil {addr} affiche-t-il le même code ?"));
                ui.label(
                    Text::new(format!("{:06}", p.code))
                        .monospace()
                        .size(32.)
                        .color(MINT),
                );
                ui.horizontal(|ui| {
                    if ui.add(button("Refuser", false)).clicked() {
                        let _ = p.reply.try_send(false);
                    }
                    if ui.add(button("Codes identiques", true)).clicked() {
                        let _ = p.reply.try_send(true);
                    }
                });
            });
            if modal.should_close() {
                let _ = p.reply.try_send(false);
            }
        } else if let Some(c) = &self.confirm {
            let msg = match c {
                Confirm::Trust(_, true, name) => {
                    format!("Faire confiance à {name} pour tous ses services Bluetooth ?")
                }
                Confirm::Trust(_, false, name) => {
                    format!("Retirer le statut de confiance de {name} ?")
                }
                Confirm::Sbc(on) => format!(
                    "{} Le changement concerne tous vos appareils Bluetooth. WirePlumber redémarrera et interrompra brièvement le son.",
                    if *on {
                        "Limiter les codecs à SBC ?"
                    } else {
                        "Retirer la règle SBC de Sonara ?"
                    }
                ),
            };
            let mut answer = None;
            let modal = egui::Modal::new(egui::Id::new("confirm")).show(ctx, |ui| {
                ui.set_width(310.);
                ui.heading("Confirmation");
                ui.label(msg);
                ui.horizontal(|ui| {
                    if ui.add(button("Annuler", false)).clicked() {
                        answer = Some(false)
                    }
                    if ui.add(button("Confirmer", true)).clicked() {
                        answer = Some(true)
                    }
                });
            });
            if modal.should_close() || answer == Some(false) {
                self.confirm = None;
            } else if answer == Some(true) {
                self.accept();
            }
        }
    }
}
impl eframe::App for View {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        while let Ok(event) = self.updates.try_recv() {
            self.receive(event);
        }
        ctx.request_repaint_after(Duration::from_millis(if self.state.pairing > 0 {
            180
        } else {
            650
        }));
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(20))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.content(ui));
            });
        self.dialogs(ctx);
    }
}
pub fn start(
    tx: mpsc::Sender<Action>,
    updates: async_channel::Receiver<Event>,
    agent: Agent,
    task: thread::JoinHandle<()>,
) -> Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("io.sonara.Sonara")
            .with_inner_size([500., 444.])
            .with_min_inner_size([400., 340.]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let shutdown = tx.clone();
    let result = eframe::run_native(
        "Sonara",
        options,
        Box::new(move |cc| {
            setup(&cc.egui_ctx);
            Ok(Box::new(View {
                tx,
                agent,
                updates,
                state: State::default(),
                out: String::new(),
                source: String::new(),
                notice: String::new(),
                confirm: None,
            }))
        }),
    );
    let _ = shutdown.send(Action::Quit);
    task.join()
        .map_err(|_| anyhow::anyhow!("Arrêt inattendu du service Bluetooth"))?;
    result.map_err(|e| anyhow::anyhow!("Ouverture de Sonara impossible · {e}"))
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
            inputs: vec![audio::Stream {
                name: "bluez_input.02_01.0".into(),
                idx: 1,
                sink: 44,
                muted: false,
                paused: false,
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
