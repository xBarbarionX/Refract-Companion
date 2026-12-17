use super::*;
use std::time::Instant;

pub(super) fn tour_action(p: Palette, label: &'static str, size: egui::Vec2) -> impl egui::Widget {
    move |ui: &mut Ui| {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
        let hot = response.hovered() || response.has_focus();
        let pressed = response.is_pointer_button_down_on();
        let t = ui
            .ctx()
            .animate_bool_with_time(response.id.with(label), hot, 0.14);
        // Keep the visual surface and click target aligned, even mid-transition.
        let (fill, text, edge) = if pressed {
            (p.accent, p.ink_on_accent(), p.active_ink)
        } else {
            (
                mix(p.surface, p.selected, t),
                mix(p.ink, p.active_ink, t),
                if response.has_focus() {
                    p.active_ink
                } else {
                    mix(p.border, p.active_ink, t)
                },
            )
        };
        ui.painter().rect(
            rect,
            p.radius.min(7),
            fill,
            Stroke::new(if response.has_focus() { 2_f32 } else { 1_f32 }, edge),
            StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::new(12.5, bold()),
            text,
        );
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

struct Step {
    page: usize,
    name: &'static str,
    body: &'static str,
    tip: &'static str,
}
const STEPS: &[Step] = &[
    Step {page:0,name:"Explore Overview",body:"Your dashboard works straight away. A dash means a reading is unavailable. CPU sensor setup is optional. Choose Next to explore or Skip tour to start using Companion.",tip:"Hover over the sidebar icons for page names. A dash means a reading is unavailable. Open CPU sensor setup. Choose LibreHardwareMonitor for the built-in reader or HWiNFO64 for shared memory. Each guide checks its own readings."},
    Step {page:1,name:"Make it yours",body:"Choose a theme under Interface. Under Dashboard, click Metric cards to show or hide readings, or choose Show all. Choose percentages or GiB for memory.",tip:"Compact layout fits more graphs side by side. Preferences lets you save, reset or transfer settings. Save & finish also saves your choices."},
    Step {page:2,name:"Preview VR notifications",body:"Try your own title and message with Preview in VR scene. You can find it here in Notifications any time. For headset delivery, start Refract, click Local dashboard at the top right to enable VR and choose Send.",tip:"Live transport saves immediately. Update last edits your most recent active manual notification. Review saved messages or turn off local recording in Notification history."},
    Step {page:2,name:"Temperature alerts",body:"Turn on Enable alerts and choose CPU and GPU limits. Check Live temperature below. VR warnings need Live transport from the previous step.",tip:"The switch saves immediately. Only sensors reporting a temperature can trigger alerts. The cooldown spaces out repeated warnings."},
    Step {page:2,name:"VR batteries",body:"Start SteamVR and turn on Monitor batteries. Choose Headset, Controllers or Trackers and set each group’s warnings. Save your choices.",tip:"Allow 15 seconds for readings. Critical stays below Low and returns to your preferred value when possible. VR warnings require Live transport and a device known to be discharging."},
    Step {page:3,name:"Tray and startup",body:"Check Background activity, then choose whether to Minimise to system tray. Under Launch with Windows, choose Enable or Disable.",tip:"Hide to system tray keeps monitoring active. Double-click the tray icon to return. Set up startup after moving the app to its permanent folder."},
    Step {page:5,name:"Check performance",body:"Run Full Benchmark tests visible and hidden performance, then restores the dashboard. This is optional. Choose Next to continue without running it.",tip:"At 60 seconds per phase, allow about 130 seconds. Restore from the tray to cancel. Copy Summary copies results to the clipboard."},
    Step {page:4,name:"Finish setup",body:"Review what you turned on below. Choose Save & finish to keep these settings. You can replay the tour from About at any time.",tip:"To revisit these steps later, go to About and choose Replay welcome tour. You can change settings at any time."},
];

fn marker() -> std::path::PathBuf {
    crate::path().with_file_name("tour-v1.done")
}
#[derive(Default)]
pub(crate) struct Guide {
    pub(super) demo: Option<Overlay>,
    start: Option<Instant>,
    pub(super) splash: bool,
    pub(super) updated: bool,
    first: bool,
    preview: bool,
    list_start: Option<Instant>,
    finished: bool,
    step: Option<usize>,
    locate: bool,
}
impl Guide {
    fn show_demo(&mut self) {
        let mut scene = Overlay::default();
        scene.play(2);
        scene.expanded = true;
        self.demo = Some(scene);
    }
    pub(crate) fn new() -> Self {
        let first = !marker().is_file();
        Self {
            demo: None,
            first,
            finished: false,
            preview: first,
            list_start: None,
            splash: true,
            updated: false,
            step: first.then_some(0),
            locate: first,
            start: None,
        }
    }
    #[cfg(windows)]
    pub(crate) fn startup_snapshot(&self) -> Self {
        Self { demo: None, start: None, splash: true, updated: self.updated,
            first: self.first, preview: false, list_start: None, finished: false,
            step: None, locate: false }
    }
    pub(super) fn index(&self) -> Option<usize> {
        self.step
    }
    pub(crate) fn reveal(&self) -> f32 {
        if self.finished {
            2.95
        } else if self.first {
            2.55
        } else {
            1.95
        }
    }
    pub(crate) fn logo(&self, ctx: &Context, p: Palette, elapsed: f32, background: bool) {
        let ease = |v: f32| {
            let x = v.clamp(0., 1.);
            x * x * (3. - 2. * x)
        };
        let enter = ease(elapsed / 0.38);
        let exit = ease((elapsed - self.reveal() + 0.42) / 0.42);
        let opacity = enter * (1. - exit);
        let bounds = ctx.screen_rect();
        let paint = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("launch"),
        ));
        if background { paint.rect_filled(
            bounds,
            0.,
            p.canvas
                .gamma_multiply(1. - ease((elapsed - self.reveal()) / 0.42)),
        ); }
        if opacity <= 0. {
            return;
        }
        let center = bounds.center() + vec2(0., -37. + 9. * (1. - enter) - 5. * exit);
        for i in 1..=16 {
            paint.circle_filled(
                center,
                31. + i as f32 * 4.,
                p.accent.gamma_multiply(0.009 * opacity),
            );
        }
        if self.finished {
            let c = center - vec2(0., 12.);
            let ring = ease(elapsed / 0.52);
            let radius = 31. + 4. * enter;
            let line = p.active_ink.gamma_multiply(opacity);
            let arc = (0..=72)
                .map(|i| {
                    let a = std::f32::consts::TAU * (ring * i as f32 / 72. - 0.25);
                    c + vec2(a.cos(), a.sin()) * radius
                })
                .collect();
            paint.add(Shape::line(arc, Stroke::new(2.7_f32, line)));
            let tick = ease((elapsed - 0.32) / 0.37);
            let a = c + vec2(-15., 0.);
            let b = c + vec2(-4., 11.);
            let end = c + vec2(17., -11.);
            if tick > 0. {
                let mut path = vec![a, a + (b - a) * (tick * 3.).min(1.)];
                if tick > 1. / 3. {
                    path.push(b + (end - b) * ((tick * 3. - 1.) / 2.));
                }
                paint.add(Shape::line(
                    path,
                    Stroke::new(4_f32, p.ink.gamma_multiply(opacity)),
                ));
            }
            // Stagger a single burst around the tick, leaving the text clear.
            for i in 0..10 {
                let t = ((elapsed - 0.48 - (i % 3) as f32 * 0.045) / 0.72).clamp(0., 1.);
                if t <= 0. || t >= 1. {
                    continue;
                }
                let angle = std::f32::consts::TAU * (i as f32 + 0.25) / 10.;
                let axis = vec2(angle.cos(), angle.sin());
                let pos = c + axis * (40. + (23. + (i % 3) as f32 * 7.) * (1. - (1. - t).powi(3)));
                let size = (std::f32::consts::PI * t).sin();
                let ink = if i % 2 == 0 { p.active_ink } else { p.ink };
                let stroke = Stroke::new(1.7_f32, ink.gamma_multiply(size * 0.85));
                paint.line_segment([pos - axis * size * 4., pos + axis * size * 4.], stroke);
                if i % 2 == 0 {
                    let cross = vec2(-axis.y, axis.x) * size * 2.8;
                    paint.line_segment([pos - cross, pos + cross], stroke);
                }
            }
            for (i, (text, y, font, ink)) in [
                ("Tour complete", 66., FontId::new(27., bold()), p.ink),
                (
                    "Your settings have been saved.",
                    102.,
                    FontId::proportional(15.),
                    p.muted,
                ),
                (
                    "Enjoy Refract Companion!",
                    128.,
                    FontId::new(14., bold()),
                    p.active_ink,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let a = ease((elapsed - 0.32 - i as f32 * 0.13) / 0.34);
                paint.text(
                    c + vec2(0., y + 6. * (1. - a)),
                    Align2::CENTER_CENTER,
                    text,
                    font,
                    ink.gamma_multiply(a * (1. - exit)),
                );
            }
            return;
        }
        let scale = 1.12 + 0.17 * enter;
        let at = |x: f32, y: f32| center + vec2(x, y) * scale;
        paint.add(Shape::closed_line(
            vec![at(0., -19.), at(21., 18.), at(-21., 18.)],
            Stroke::new(3.0_f32, p.active_ink.gamma_multiply(opacity)),
        ));
        paint.add(Shape::line(
            vec![
                at(-23., 6.),
                at(-7., 6.),
                at(-2., -4.),
                at(4., 9.),
                at(9., 3.),
                at(23., 3.),
            ],
            Stroke::new(2.4_f32, p.ink.gamma_multiply(opacity)),
        ));
        if self.updated && !self.first {
            let a = ease((elapsed - 0.45) / 0.42);
            paint.text(
                center + vec2(0., 132. + 10. * (1. - a)),
                Align2::CENTER_CENTER,
                concat!("Updated to v", env!("CARGO_PKG_VERSION")),
                FontId::new(15., bold()),
                p.active_ink.gamma_multiply(a * (1. - exit)),
            );
        }
        let text_alpha = ease((elapsed - 0.12) / 0.36) * (1. - exit);
        paint.text(
            center + vec2(0., 60.),
            Align2::CENTER_CENTER,
            if self.first {
                "Welcome to"
            } else {
                "Welcome back to"
            },
            FontId::proportional(15.),
            p.muted.gamma_multiply(text_alpha),
        );
        paint.text(
            center + vec2(0., 93.),
            Align2::CENTER_CENTER,
            "Refract Companion",
            FontId::new((bounds.width() / 14.).min(29.), bold()),
            p.ink.gamma_multiply(text_alpha),
        );
    }
    pub(super) fn launch(&mut self, ctx: &Context, p: Palette) -> bool {
        if !self.splash {
            return false;
        }
        let elapsed = self
            .start
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs_f32();
        if elapsed >= self.reveal() + 0.42
            || ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.pointer.any_pressed())
        {
            self.splash = false;
            ctx.request_repaint();
            return false;
        }
        ctx.request_repaint();
        self.logo(ctx, p, elapsed, true);
        elapsed < self.reveal()
    }
    pub(super) fn sync(&mut self, page: usize) {
        if self.step.is_some_and(|i| STEPS[i].page != page) {
            self.step = STEPS.iter().position(|s| s.page == page);
            self.locate = true;
        }
    }
    pub(super) fn anchor(&mut self, ui: &mut Ui, index: usize) {
        if self.step == Some(index) && self.locate {
            ui.scroll_to_cursor(Some(Align::Min));
            self.locate = false;
        }
    }
}
impl App {
    pub(super) fn begin_tour(&mut self) {
        self.guide.finished = false;
        self.guide.preview = true;
        self.guide.list_start = None;
        self.guide.step = Some(0);
        self.guide.locate = true;
        self.page = 0;
    }
    fn end_tour(&mut self, save: bool) {
        if save {
            self.theme.live_transport = self.live;
            self.theme.temperature_alerts = self.alerts;
            self.theme.cpu_limit = self.cpu_limit;
            self.theme.gpu_limit = self.gpu_limit;
            if let Err(e) = crate::save(&self.theme) {
                self.report(Err(format!("Could not save preferences: {e}")));
                return;
            }
        }
        if save {
            self.saved = self.theme.clone();
        }
        let file = marker();
        let result = std::fs::create_dir_all(file.parent().unwrap())
            .and_then(|_| std::fs::write(file, b"1"));
        self.guide.preview = false;
        self.guide.step = None;
        self.page = 0;
        if let Err(e) = result {
            self.report(Err(format!("Could not remember tour completion: {e}")))
        } else if save {
            self.guide.finished = true;
            self.guide.updated = false;
            self.guide.splash = true;
            self.guide.start = None;
        }
    }
    pub(super) fn tour_card(&mut self, ui: &mut Ui, p: Palette, opacity: f32) {
        let Some(i) = self.guide.index() else { return };
        if self.guide.locate {
            ui.ctx()
                .data_mut(|d| d.remove::<usize>(egui::Id::new("open-tip")));
        }
        let s = &STEPS[i];
        let last = i + 1 == STEPS.len();
        let mut next = None;
        card(p).inner_margin(Margin::symmetric(12,9)).stroke(Stroke::new(1_f32,p.active_ink.gamma_multiply(0.45))).show(ui,|ui|{
            ui.set_min_width(ui.available_width());
            ui.set_opacity(opacity);
            ui.horizontal_wrapped(|ui|{
                ui.label(title(format!("{} / {}    {}   /   {}",i+1,STEPS.len(),PAGES[s.page],s.name),14.,p.active_ink));
                if ui.add(tour_action(p,"Tip",vec2(52.,26.))).on_hover_text(s.tip).clicked(){
                ui.ctx().data_mut(|d|{let id=egui::Id::new("open-tip");if d.get_temp::<usize>(id)==Some(i){d.remove::<usize>(id);}else{d.insert_temp(id,i);}});
                }
            });
            ui.label(RichText::new(s.body).size(12.5).color(p.ink));
            if ui.ctx().data(|d|d.get_temp::<usize>(egui::Id::new("open-tip")))==Some(i){
                ui.label(small(s.tip,p));
                if ui.add(tour_action(p,"Close tip",vec2(86.,26.))).clicked(){ui.ctx().data_mut(|d|d.remove::<usize>(egui::Id::new("open-tip")));}
            }
            ui.set_opacity(1.);
            ui.horizontal_wrapped(|ui|{
                if primary(ui,p,if last{"Save & finish"}else{"Next"},true).clicked(){
                    if last{self.end_tour(true)}else{next=Some(i+1)}
                }
                if i==2 && ui.button("Replay VR demo").clicked(){self.guide.show_demo();}
                if i>0 && ui.add(tour_action(p,"Back",vec2(66.,30.))).clicked(){next=Some(i-1);}
                if ui.add(tour_action(p,"Skip tour",vec2(94.,30.))).on_hover_text("Leave setup without an extra save. Changes already saved will stay in effect.").clicked(){self.end_tour(false);}
            });
        });
        if let Some(n) = next {
            if i == 1 && n == 2 {
                self.guide.show_demo();
            }
            self.guide.step = Some(n);
            self.page = STEPS[n].page;
            self.guide.locate = true;
            ui.ctx().request_repaint();
        }
    }
}

const STAGGER: f32 = 0.34;
fn appear(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn item_alpha(seconds: f32, i: usize) -> f32 {
    appear((seconds - 0.24 - i as f32 * STAGGER) / 0.42)
}
impl App {
    pub(super) fn preview_tour(&mut self, ctx: &Context, p: Palette) -> bool {
        if !self.guide.preview {
            return false;
        }
        let start = self.guide.list_start.get_or_insert_with(Instant::now);
        let seconds = start.elapsed().as_secs_f32();
        let ready = item_alpha(seconds, STEPS.len());
        let done = ready >= 1.;
        if !done {
            ctx.request_repaint();
        }
        let mut begin = false;
        let mut skip = false;
        let mut reveal = false;
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.canvas))
            .show(ctx, |ui| {
                let bounds = ui.max_rect();
                let width = (bounds.width() * 0.76).clamp(260., 760.);
                let compact = bounds.height() < 470.;
                let top = if compact { 51. } else { 82. };
                let bottom = if compact { 56. } else { 78. };
                let stride =
                    ((bounds.height() - top - bottom - 12.) / STEPS.len() as f32).clamp(21., 62.);
                let height = top + stride * STEPS.len() as f32 + bottom;
                let origin = bounds.center() - vec2(width, height) * 0.5;
                let mid = origin.x + width * 0.5;
                let paint = ui.painter().clone();
                let intro = appear(seconds / 0.4);
                paint.text(
                    pos2(mid, origin.y + 10.),
                    Align2::CENTER_CENTER,
                    "REFRACT   /   GUIDED TOUR",
                    FontId::new(11., bold()),
                    p.active_ink.gamma_multiply(intro),
                );
                paint.text(
                    pos2(mid, origin.y + if compact { 33. } else { 44. }),
                    Align2::CENTER_CENTER,
                    "What we'll explore",
                    FontId::new(if compact { 21. } else { 27. }, bold()),
                    p.ink.gamma_multiply(intro),
                );
                for (i, step) in STEPS.iter().enumerate() {
                    let t = item_alpha(seconds, i);
                    if t <= 0. {
                        continue;
                    }
                    let y = origin.y + top + (i as f32 + 0.5) * stride + 7. * (1. - t);
                    let r = Rect::from_center_size(
                        pos2(mid, y),
                        vec2(width, stride - if compact { 2. } else { 5. }),
                    );
                    paint.rect_filled(r, p.radius.min(9), p.surface.gamma_multiply(t));
                    let badge = pos2(r.left() + 22., y);
                    paint.circle_filled(
                        badge,
                        ((stride - 5.) * 0.43).min(13.),
                        p.selected.gamma_multiply(t),
                    );
                    paint.text(
                        badge,
                        Align2::CENTER_CENTER,
                        format!("{}", i + 1),
                        FontId::new(if compact { 10. } else { 12. }, bold()),
                        p.active_ink.gamma_multiply(t),
                    );
                    paint.text(
                        pos2(r.left() + 45., y),
                        Align2::LEFT_CENTER,
                        step.name,
                        FontId::new(if compact { 12. } else { 14. }, bold()),
                        p.ink.gamma_multiply(t),
                    );
                    if width >= 405. {
                        paint.text(
                            pos2(r.right() - 15., y),
                            Align2::RIGHT_CENTER,
                            PAGES[step.page],
                            FontId::proportional(12.),
                            p.muted.gamma_multiply(t),
                        );
                    }
                }
                let y = origin.y + top + stride * STEPS.len() as f32;
                let action_size = vec2(
                    ((width - 12.) * 0.5).min(172.),
                    if compact { 36. } else { 42. },
                );
                let center = pos2(mid, y + bottom * 0.5);
                let offset = vec2(action_size.x * 0.5 + 6., 0.);
                let button = Rect::from_center_size(center + offset, action_size);
                let skip_rect = Rect::from_center_size(center - offset, action_size);
                skip = ui
                    .put(skip_rect, tour_action(p, "Skip tour", action_size))
                    .clicked();
                if ready > 0. {
                    ui.scope(|ui| {
                        ui.set_opacity(ready);
                        if !done {
                            ui.disable();
                        }
                        begin = ui
                            .put(
                                button,
                                Button::new(title("Let's get started", 13., p.ink_on_accent()))
                                    .corner_radius(p.radius.min(7))
                                    .fill(p.accent),
                            )
                            .clicked();
                    });
                } else {
                    reveal = ui
                        .put(button, tour_action(p, "Show all steps", action_size))
                        .clicked();
                }
            });
        if reveal {
            self.guide.list_start = Some(Instant::now() - std::time::Duration::from_secs(4));
        }
        if skip || begin {
            self.guide.preview = false;
            self.guide.list_start = None;
            if skip {
                self.end_tour(false);
            } else {
                self.motion = PageMotion::default();
                self.motion.progress((0, None), ctx.input(|i| i.time));
            }
            ctx.request_repaint();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn frame(ctx: &Context, app: &mut App, events: Vec<egui::Event>) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(960., 700.))),
                events,
                ..Default::default()
            },
            |ctx| app.draw_surface(ctx, false),
        )
    }
    fn click(ctx: &Context, app: &mut App, label: &str) {
        frame(ctx, app, vec![]);
        let out = frame(ctx, app, vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() / 2.),
                _ => None,
            })
            .unwrap_or_else(|| {
                panic!(
                    "missing button {label}: {:?}",
                    out.shapes
                        .iter()
                        .filter_map(|s| match &s.shape {
                            Shape::Text(t) => Some(t.galley.text()),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                )
            });
        frame(ctx, app, vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                ctx,
                app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }],
            );
        }
    }
    #[cfg(windows)]
    #[test]
    fn access_button_only_for_denied_reader() {
        let ctx = Context::default();
        let mut a = App::new(&ctx);
        a.sample.libre_detail = "Admin no | PawnIO started | Access denied (5)".into();
        frame(&ctx, &mut a, vec![]);
        click(&ctx, &mut a, "CPU sensor setup");
        frame(&ctx, &mut a, vec![]);
        click(&ctx, &mut a, "LibreHardwareMonitor");
        click(&ctx, &mut a, "Check access");
        click(&ctx, &mut a, "Next");
        let shown = |a: &mut App| {
            frame(&ctx, a, vec![]).shapes.iter().any(
                |s| matches!(&s.shape,Shape::Text(t) if t.galley.text()=="Enable CPU monitoring"),
            )
        };
        assert!(shown(&mut a));
        a.sample.libre_detail = "Admin yes | Access OK".into();
        assert!(!shown(&mut a));
    }
    #[test]
    fn switch_cpu_guides_and_verify_shortcuts() {
        let ctx = Context::default();
        let mut a = App::new(&ctx);
        frame(&ctx, &mut a, vec![]);
        let has = |a: &mut App, name: &str| {
            frame(&ctx, a, vec![])
                .shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()==name))
        };
        for name in ["CPU sensor setup", "LibreHardwareMonitor", "Next"] {
            click(&ctx, &mut a, name);
        }
        assert!(has(&mut a, "Set up PawnIO"));
        for name in ["Next", "Next", "Check readings"] {
            click(&ctx, &mut a, name);
        }
        a.sample.cpu_temp = Some(53.);
        a.sample.cpu_power = Some(65.);
        assert!(has(&mut a, "Waiting for readings"));
        a.sample.libre_cpu = [true, true];
        assert!(has(&mut a, "Both readings verified"));
        for name in [
            "Switch guide",
            "HWiNFO64",
            "Switch guide",
            "LibreHardwareMonitor",
            "Check readings",
            "Back",
        ] {
            click(&ctx, &mut a, name);
        }
        assert!(has(&mut a, "Check the built-in reader"));
        click(&ctx, &mut a, "Back");
        assert!(has(&mut a, "Choose your CPU guide"));
    }
    #[test]
    fn open_sensor_setup() {
        let ctx = Context::default();
        let mut a = App::new(&ctx);
        frame(&ctx, &mut a, vec![]);
        click(&ctx, &mut a, "CPU sensor setup");
        frame(&ctx, &mut a, vec![]);
        let out = frame(&ctx, &mut a, vec![]);
        assert!(out
            .shapes
            .iter()
            .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()=="HWiNFO64")));
        for name in [
            "HWiNFO64",
            "Next",
            "Back",
            "Next",
            "Next",
            "Next",
            "Check readings",
        ] {
            click(&ctx, &mut a, name);
        }
        let has = |out: egui::FullOutput, name: &str| {
            out.shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()==name))
        };
        assert!(has(frame(&ctx, &mut a, vec![]), "Waiting for readings"));
        a.sample.cpu_temp = Some(60.);
        a.sample.cpu_power = Some(55.);
        a.sample.libre_cpu = [true, true];
        assert!(has(frame(&ctx, &mut a, vec![]), "Waiting for readings"));
        a.sample.hw_check = [Some(63.), None];
        assert!(has(frame(&ctx, &mut a, vec![]), "One reading available"));
        a.sample.hw_check = [Some(63.), Some(56.)];
        assert!(has(frame(&ctx, &mut a, vec![]), "Both readings verified"));
        click(&ctx, &mut a, "Back to Overview");
    }
    #[test]
    fn preview_button_round_trip_while_live() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.page = 2;
        app.live = true;
        app.last_id = Some("existing".into());
        frame(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, "Preview in VR scene");
        assert!(app.overlay.expanded);
        click(&ctx, &mut app, "Critical battery");
        click(&ctx, &mut app, "Back to Notifications");
        assert!(!app.overlay.expanded);
        assert_eq!(app.page, 2);
        assert!(app.pending.is_none() && app.live);
        assert_eq!(app.last_id.as_deref(), Some("existing"));
    }
    #[test]
    fn memory_display_changes_without_losing_percentages() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.sample.ram = Some(25.);
        app.sample.vram = Some(50.);
        app.sample.used_gib = [Some(8.), Some(6.)];
        app.history.push_back(app.sample.clone());
        app.theme.graph = 3;
        for (used, labels) in [
            (false, ["25.0 %", "50.0 %"]),
            (true, ["8.0 GiB", "6.0 GiB"]),
        ] {
            app.theme.memory_used = used;
            frame(&ctx, &mut app, vec![]);
            let out = frame(&ctx, &mut app, vec![]);
            for label in labels {
                assert!(
                    out.shapes
                        .iter()
                        .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()==label)),
                    "{label}"
                );
            }
        }
        assert_eq!(app.history[0].ram, Some(25.));
        app.save_preferences("Saved");
        assert!(App::new(&ctx).theme.memory_used);
        std::fs::remove_dir_all(crate::path().parent().unwrap()).unwrap();
    }
    #[test]
    fn header_switch_saves_across_pages() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.guide = Guide::default();
        click(&ctx, &mut app, "Local dashboard");
        assert!(app.live && App::new(&ctx).live);
        app.page = 2;
        click(&ctx, &mut app, "VR sending on");
        assert!(!app.live && !App::new(&ctx).live);
        std::fs::remove_dir_all(crate::path().parent().unwrap()).unwrap();
    }
    #[test]
    fn launch_tour_and_return() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.guide = Guide::new();
        assert!(app.guide.first);
        for (first, text) in [(true, "Welcome to"), (false, "Welcome back to")] {
            app.guide.first = first;
            app.guide.start = Some(Instant::now() - Duration::from_millis(560));
            let out = frame(&ctx, &mut app, vec![]);
            assert!(out
                .shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()==text)));
        }
        app.guide.start = Some(Instant::now() - Duration::from_secs(3));
        frame(&ctx, &mut app, vec![]);
        assert!(!app.guide.splash);
        assert!(app.guide.preview);
        click(&ctx, &mut app, "Show all steps");
        let list = frame(&ctx, &mut app, vec![]);
        for step in STEPS {
            assert!(list
                .shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()==step.name)));
        }
        click(&ctx, &mut app, "Let's get started");
        assert!(!app.guide.preview);
        click(&ctx, &mut app, "Next");
        click(&ctx, &mut app, "Back");
        for (i, s) in STEPS.iter().enumerate() {
            if i == 2 {
                let draft = (app.title.clone(), app.body.clone(), app.live);
                assert!(app.guide.demo.is_some());
                click(&ctx, &mut app, "Temperature");
                click(&ctx, &mut app, "Continue tour");
                assert!(app.guide.demo.is_none());
                click(&ctx, &mut app, "Replay VR demo");
                click(&ctx, &mut app, "Continue tour");
                assert_eq!(draft, (app.title.clone(), app.body.clone(), app.live));
                assert!(!app.overlay.expanded);
            }
            assert_eq!(app.guide.step, Some(i));
            assert_eq!(app.page, s.page);
            let frame_out = frame(&ctx, &mut app, vec![]);
            let has = |label: &str| {
                frame_out
                    .shapes
                    .iter()
                    .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()==label))
            };
            if (2..=4).contains(&i) {
                for (j, label) in ["Transport", "Temperature alerts", "VR batteries - OpenVR"]
                    .iter()
                    .enumerate()
                {
                    assert_eq!(has(label), i == j + 2, "step {i}: {label}");
                }
            }
            if i == 4 {
                app.theme.battery.enabled = true;
            }
            click(
                &ctx,
                &mut app,
                if i + 1 == STEPS.len() {
                    "Save & finish"
                } else {
                    "Next"
                },
            );
        }
        assert_eq!(app.page, 0);
        assert!(crate::load().battery.enabled);
        assert!(!crate::load().live_transport);
        assert!(app.guide.finished && app.guide.splash);
        app.guide.start = Some(Instant::now() - Duration::from_millis(1100));
        let out = frame(&ctx, &mut app, vec![]);
        for line in [
            "Tour complete",
            "Your settings have been saved.",
            "Enjoy Refract Companion!",
        ] {
            assert!(out
                .shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()==line)));
        }
        app.guide.start = Some(Instant::now() - Duration::from_secs(4));
        frame(&ctx, &mut app, vec![]);
        assert!(!app.guide.splash && app.page == 0);
        let returning = Guide::new();
        assert!(
            !returning.preview && returning.splash && !returning.first && returning.step.is_none()
        );
        app.page = 4;
        click(&ctx, &mut app, "Replay welcome tour");
        assert_eq!(app.guide.step, Some(0));
        assert!(app.guide.preview);
        click(&ctx, &mut app, "Skip tour");
        assert!(app.guide.step.is_none());
        std::fs::remove_dir_all(marker().parent().unwrap()).unwrap();
    }
    #[test]
    fn failed_save_never_celebrates() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.begin_tour();
        let path = crate::path();
        std::fs::create_dir_all(&path).unwrap();
        app.end_tour(true);
        assert!(!app.guide.splash && !app.guide.finished && app.guide.step.is_some());
        assert!(!marker().exists());
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
    #[test]
    fn skip_is_remembered_without_changing_settings() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.begin_tour();
        app.end_tour(false);
        assert!(!app.guide.splash);
        assert!(!Guide::new().first);
        assert!(!crate::path().exists());
        std::fs::remove_dir_all(marker().parent().unwrap()).unwrap();
    }
}

#[test]
fn preview_sequence() {
    assert_eq!(STEPS.len(), 8);
    for i in 0..STEPS.len() {
        let t = 0.45 + i as f32 * STAGGER;
        assert!((item_alpha(t, i) - 0.5).abs() < 0.001);
        assert_eq!(item_alpha(t, i + 1), 0.);
    }
    assert_eq!(item_alpha(3.5, 8), 1.);
}

#[test]
fn tour_actions_hover_and_press_both_themes() {
    for label in ["Show all steps", "Skip tour", "Back"] {
        for dark in [true, false] {
            let ctx = Context::default();
            install_fonts(&ctx);
            let p = Palette::new(&Theme {
                dark,
                ..Default::default()
            });
            let mut time = 0.;
            let mut draw = |point, press: Option<bool>| {
                time += 0.04;
                let mut events = vec![egui::Event::PointerMoved(point)];
                if let Some(pressed) = press {
                    events.push(egui::Event::PointerButton {
                        pos: point,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    });
                }
                let mut hit = false;
                let out = ctx.run(
                    egui::RawInput {
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            hit = ui.add(tour_action(p, label, vec2(172., 42.))).clicked();
                        });
                    },
                );
                let fill = out
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        Shape::Rect(r) if (r.rect.width() - 172.).abs() < 0.01 => Some(r.fill),
                        _ => None,
                    })
                    .unwrap();
                (out.platform_output.cursor_icon, fill, hit)
            };
            let outside = pos2(220., 200.);
            let inside = pos2(46., 22.);
            assert_eq!(draw(outside, None).1, p.surface);
            for _ in 0..8 {
                draw(inside, None);
            }
            assert_eq!(
                draw(inside, None),
                (egui::CursorIcon::PointingHand, p.selected, false)
            );
            assert_eq!(draw(inside, Some(true)).1, p.accent);
            assert!(draw(inside, Some(false)).2);
            for _ in 0..8 {
                draw(outside, None);
            }
            assert_eq!(draw(outside, None).1, p.surface);
        }
    }
}
