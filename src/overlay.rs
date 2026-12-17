use super::*;
use std::time::{Duration, Instant};

pub(crate) struct Overlay {
    pub(super) expanded: bool,
    example: usize,
    started: Option<Instant>,
    offset: f32,
    night: bool,
    anchor: egui::Vec2,
    scale: f32,
}
impl Default for Overlay {
    fn default() -> Self {
        Self {
            expanded: false,
            example: 0,
            started: None,
            offset: 0.,
            night: true,
            anchor: vec2(0.5, 0.22),
            scale: 1.,
        }
    }
}
impl Overlay {
    pub(super) fn draft(&mut self) {
        self.example = 0;
        self.seek(0.);
    }
    pub(super) fn play(&mut self, example: usize) {
        self.example = example;
        self.offset = 0.;
        self.started = Some(Instant::now());
    }
    fn time(&self) -> f32 {
        self.offset + self.started.map_or(0., |t| t.elapsed().as_secs_f32())
    }
    fn seek(&mut self, t: f32) {
        self.offset = t;
        self.started = None;
    }
}
fn opacity(time: f32, total: f32) -> f32 {
    let t = (time.min(total - time) / (total * 0.3).min(0.32)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl App {
    pub(super) fn overlay_panel(&mut self, ui: &mut Ui, p: Palette) {
        self.draw_scene(ui, p, false);
    }
    pub(super) fn draw_scene(&mut self, ui: &mut Ui, p: Palette, demo: bool) {
        let state = &mut self.overlay;
        let large = state.expanded;
        ui.horizontal_wrapped(|ui| {
            if large
                && ((if demo {
                    primary(ui, p, "Continue tour", true)
                } else {
                    ui.button("Back to Notifications")
                })
                .clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::Escape)))
            {
                state.expanded = false;
            }
            ui.label(title(
                if demo {
                    "3 / 8    Notifications   /   Try the VR preview"
                } else {
                    "VR overlay preview"
                },
                14.,
                p.ink,
            ));
            if !large && ui.button("Expand").clicked() {
                state.expanded = true;
            }
        });
        ui.label(small(
            if demo {"This is a sample, not a real alert. Drag the card, choose Temperature or replay the animation. Nothing is sent to VR. Find this later in Notifications > Preview in VR scene."} else {"Local simulation only. Actual headset styling and placement may differ."},
            p,
        ));
        ui.horizontal_wrapped(|ui| {
            for (i, name) in [
                "Your message",
                "Temperature",
                "Low battery",
                "Critical battery",
            ]
            .iter()
            .enumerate()
            {
                if choice(ui, p, name, state.example == i).clicked() {
                    state.play(i);
                }
            }
        });
        let (subject, body, level, total) = match state.example {
            1 => ("GPU temperature", "86.0 °C (limit 85 °C)", 2, 8.),
            2 => (
                "Low VR battery",
                "Left controller 15%, Tracker 1 12%",
                2,
                8.,
            ),
            3 => ("Critical VR battery", "Headset 5%", 3, 8.),
            _ => (
                self.title.as_str(),
                self.body.as_str(),
                self.level,
                self.duration,
            ),
        };
        let width = ui.available_width();
        let height = if large {
            (ui.available_height() - 115.).max(215.)
        } else {
            (width * 0.43).clamp(208., 330.)
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
        if let Some(pos) = response.interact_pointer_pos() {
            if response.clicked() || response.dragged() {
                state.anchor =
                    ((pos - rect.min) / rect.size()).clamp(egui::Vec2::ZERO, vec2(1., 1.));
            }
        }
        response
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text("Click or drag to position the simulated overlay");
        let time = state.time().min(total);
        if time >= total {
            state.seek(total);
        }
        let sample = state.started.is_none() && time == 0.;
        let alpha = if sample { 1. } else { opacity(time, total) };
        if ui.is_rect_visible(rect) {
            let paint = ui.painter_at(rect);
            landscape(&paint, rect, state.night);
            if subject.trim().is_empty() && body.trim().is_empty() {
                paint.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "Enter a title or message",
                    FontId::new(15., bold()),
                    Color32::WHITE,
                );
            } else if alpha > 0. {
                toast(
                    &paint,
                    rect,
                    state,
                    (subject, body),
                    level,
                    alpha,
                    1. - time / total,
                );
            }
            if state.started.is_some() && !self.bench.running() {
                ui.ctx().request_repaint_after(Duration::from_millis(
                    if time < 0.38 || total - time < 0.38 {
                        16
                    } else {
                        50
                    },
                ));
            }
        }
        ui.horizontal_wrapped(|ui| {
            if primary(ui, p, if sample { "Play" } else { "Replay" }, true).clicked() {
                state.play(state.example);
            }
            if ui
                .add_enabled(
                    time > 0. && time < total,
                    Button::new(if state.started.is_some() {
                        "Pause"
                    } else {
                        "Resume"
                    }),
                )
                .clicked()
            {
                if state.started.is_some() {
                    state.seek(time)
                } else {
                    state.started = Some(Instant::now());
                }
            }
            let mut scrub = time;
            ui.spacing_mut().slider_width = (width - 295.).clamp(70., 480.);
            if styled_slider(
                ui,
                p,
                egui::Slider::new(&mut scrub, 0.0..=total)
                    .show_value(false)
                    .smart_aim(false),
            )
            .changed()
            {
                state.seek(scrub);
            }
            ui.label(small(format!("{time:.1} / {total:.1} s"), p));
        });
        ui.horizontal_wrapped(|ui| {
            for (night, label) in [(true, "Moonlight"), (false, "Sunset")] {
                if choice(ui, p, label, state.night == night).clicked() {
                    state.night = night;
                }
            }
            ui.spacing_mut().slider_width = (width - 420.).clamp(115., 255.);
            styled_slider(
                ui,
                p,
                egui::Slider::new(&mut state.scale, 0.75..=1.5)
                    .text("Size")
                    .suffix("×"),
            );
            if ui.button("Reset view").clicked() {
                state.anchor = vec2(0.5, 0.22);
                state.scale = 1.;
                state.night = true;
            }
        });
        ui.label(small(
            "Drag to reposition. Size and placement apply only to this preview.",
            p,
        ));
    }
}

fn landscape(p: &egui::Painter, r: Rect, night: bool) {
    let at = |x: f32, y: f32| r.min + r.size() * vec2(x, y);
    let (sky, haze, lake, ridge, near) = if night {
        (
            rgb([9, 14, 44]),
            rgb([125, 111, 198]),
            rgb([14, 35, 63]),
            rgb([46, 53, 111]),
            rgb([8, 21, 39]),
        )
    } else {
        (
            rgb([71, 100, 163]),
            rgb([255, 177, 117]),
            rgb([47, 65, 104]),
            rgb([117, 82, 123]),
            rgb([27, 35, 58]),
        )
    };
    let mut mesh = egui::Mesh::default();
    for (y, c) in [
        (0., sky),
        (0.48, mix(sky, haze, 0.78)),
        (0.69, haze),
        (0.70, mix(haze, lake, 0.65)),
        (1., lake),
    ] {
        let n = mesh.vertices.len() as u32;
        mesh.colored_vertex(at(0., y), c);
        mesh.colored_vertex(at(1., y), c);
        if n >= 2 {
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n, n - 1, n + 1);
        }
    }
    p.add(Shape::mesh(mesh));
    let noise = |i: u32| (i.wrapping_mul(2654435761).rotate_left(11) % 1009) as f32 / 1009.;
    if night {
        for i in 1..95 {
            p.circle_filled(
                at(noise(i), noise(i * 37) * 0.49),
                0.35 + noise(i * 73) * 0.65,
                Color32::from_white_alpha(150),
            );
        }
    }
    let sun = if night {
        rgb([226, 240, 255])
    } else {
        rgb([255, 239, 179])
    };
    let center = at(0.76, if night { 0.32 } else { 0.48 });
    for i in (1..=10).rev() {
        p.circle_filled(
            center,
            r.height() * (0.061 + i as f32 * 0.012),
            sun.gamma_multiply(0.025),
        );
    }
    p.circle_filled(center, r.height() * 0.061, sun);
    for layer in 0..3 {
        let color = mix(ridge, near, layer as f32 * 0.4);
        let mut m = egui::Mesh::default();
        for i in 0..=80 {
            let x = i as f32 / 80.;
            let y = 0.54 + 0.065 * layer as f32 - 0.29 * (x - 0.59).abs()
                + 0.055 * (x * 19. + layer as f32 * 3.).sin()
                + 0.06 * noise(i + layer * 178);
            let n = m.vertices.len() as u32;
            m.colored_vertex(at(x, y.min(0.686)), color);
            m.colored_vertex(at(x, 0.695), mix(color, haze, 0.16));
            if n >= 2 {
                m.add_triangle(n - 2, n - 1, n);
                m.add_triangle(n, n - 1, n + 1);
            }
        }
        p.add(Shape::mesh(m));
    }
    for i in 1..125 {
        let x = noise(29 * i);
        let y = 0.70 + 0.30 * noise(i * 7);
        let c = if (x - 0.76).abs() < 0.055 { sun } else { haze };
        p.line_segment(
            [at(x, y), at(x + 0.005 + noise(i) * 0.048, y)],
            Stroke::new(1_f32, c.gamma_multiply(0.32)),
        );
    }
    for side in [0., 1.] {
        let dir = 1. - 2. * side;
        p.add(Shape::convex_polygon(
            vec![at(side, 0.70), at(side + dir * 0.40, 1.), at(side, 1.)],
            near,
            Stroke::NONE,
        ));
        for i in 0..32 {
            let x = i as f32 * 0.009;
            let base = at(side + dir * x, 0.73 + x * 0.75);
            let h = r.height() * (0.33 - x) * (0.65 + noise(i + side as u32 * 64));
            for j in 0..3 {
                let b = base - vec2(0., h * 0.22 * j as f32);
                let w = h * (0.17 - 0.029 * j as f32);
                p.add(Shape::convex_polygon(
                    vec![b - vec2(w, 0.), b - vec2(0., h * 0.59), b + vec2(w, 0.)],
                    near,
                    Stroke::NONE,
                ));
            }
        }
    }
}

fn toast(
    p: &egui::Painter,
    r: Rect,
    s: &Overlay,
    (subject, body): (&str, &str),
    level: usize,
    alpha: f32,
    left: f32,
) {
    let k = s
        .scale
        .min((r.width() / 305.).max(0.65))
        .min(r.height() / 160.);
    let width = (364. * k).min(r.width() - 16.).max(1.);
    let accent = rgb([
        [108, 188, 255],
        [79, 224, 167],
        [255, 193, 88],
        [255, 106, 121],
    ][level]);
    let layout = |text: &str, font: FontId, rows: usize| {
        let mut job = egui::text::LayoutJob::simple(
            text.chars().take(512).collect(),
            font,
            Color32::WHITE,
            (width - 65. * k).max(1.),
        );
        job.wrap.max_rows = rows;
        job.wrap.break_anywhere = true;
        p.layout_job(job)
    };
    let head = layout(subject.trim(), FontId::new(15. * k, bold()), 1);
    let msg = layout(body.trim(), FontId::proportional(13. * k), 3);
    let h = 42. * k
        + if subject.trim().is_empty() {
            0.
        } else {
            head.size().y + 3. * k
        }
        + if body.trim().is_empty() {
            0.
        } else {
            msg.size().y
        };
    let size = vec2(width, h);
    let mut center = r.min + r.size() * s.anchor;
    center.y += (1. - alpha) * 10. * k;
    let margin = size * 0.5 + vec2(5., 5.);
    let card = Rect::from_center_size(
        center.clamp(r.min + margin, (r.max - margin).max(r.min + margin)),
        size,
    );
    let mut q = p.clone();
    q.set_opacity(alpha);
    for i in 1..=5 {
        q.rect_filled(
            card.translate(vec2(0., 4.)).expand(i as f32 * 1.5),
            13.,
            Color32::from_black_alpha(14),
        );
    }
    q.rect(
        card,
        11.,
        Color32::from_rgba_unmultiplied(12, 17, 28, 237),
        Stroke::new(1_f32, Color32::from_white_alpha(55)),
        StrokeKind::Inside,
    );
    let icon = card.min + vec2(26., 25.) * k;
    q.circle_filled(icon, 13. * k, accent.gamma_multiply(0.18));
    if level == 1 {
        q.add(Shape::line(
            vec![
                icon + vec2(-6., 0.) * k,
                icon + vec2(-2., 4.) * k,
                icon + vec2(6., -5.) * k,
            ],
            Stroke::new(2. * k, accent),
        ));
    } else {
        q.text(
            icon,
            Align2::CENTER_CENTER,
            ["i", "", "!", "×"][level],
            FontId::new(16. * k, bold()),
            accent,
        );
    }
    let mut pos = card.min + vec2(48., 10.) * k;
    q.text(
        pos,
        Align2::LEFT_TOP,
        format!("REFRACT COMPANION   /   {}", LEVELS[level].to_uppercase()),
        FontId::new(9. * k, bold()),
        accent,
    );
    pos.y += 16. * k;
    if !subject.trim().is_empty() {
        let dy = head.size().y;
        q.galley_with_override_text_color(pos, head, Color32::WHITE);
        pos.y += dy + 3. * k;
    }
    if !body.trim().is_empty() {
        q.galley_with_override_text_color(pos, msg, rgb([212, 221, 234]));
    }
    let a = card.left_bottom() + vec2(13., -6.);
    let length = (width - 26.).max(0.);
    for (fraction, color) in [(1., Color32::from_white_alpha(32)), (left, accent)] {
        q.line_segment(
            [a, a + vec2(length * fraction, 0.)],
            Stroke::new(1.7_f32, color),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fades_fit_all_durations() {
        for d in [0.5, 8., 300.] {
            assert_eq!(opacity(0., d), 0.);
            assert_eq!(opacity(d / 2., d), 1.);
            assert_eq!(opacity(d, d), 0.);
        }
        let mut o = Overlay::default();
        o.play(3);
        o.seek(2.5);
        assert_eq!(o.time(), 2.5);
        assert!(o.started.is_none());
    }
    #[test]
    fn local_scene_does_not_send() {
        let ctx = Context::default();
        let mut a = App::new(&ctx);
        a.page = 2;
        a.live = true;
        a.last_id = Some("active".into());
        a.overlay.expanded = true;
        a.body = "Long notification ".repeat(500);
        for i in 0..4 {
            a.level = i;
            for sample in 0..4 {
                a.overlay.play(sample);
                a.overlay.seek(1.);
                a.overlay.night = i % 2 == 0;
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            vec2(if i < 2 { 425. } else { 1100. }, 650.),
                        )),
                        ..Default::default()
                    },
                    |ctx| a.draw_surface(ctx, false),
                );
                assert!(output.shapes.iter().any(|s|matches!(&s.shape,Shape::Text(t) if t.galley.text().starts_with("REFRACT COMPANION   /"))));
                assert!(a.live && a.pending.is_none());
                assert_eq!(a.last_id.as_deref(), Some("active"));
                assert_eq!(a.title, "Test notification");
            }
        }
    }
}

#[test]
fn preview_tracks_match_shared_style() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    for dark in [true, false] {
        app.theme.dark = dark;
        let p = Palette::new(&app.theme);
        for expanded in [false, true] {
            app.overlay.expanded = expanded;
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 740.))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.overlay_panel(ui, p));
                },
            );
            let rails=out.shapes.iter().filter(|s|matches!(&s.shape,Shape::Rect(r) if r.rect.width()>65. && r.rect.height()<14. && r.fill==mix(p.surface,p.ink,0.34))).count();
            assert!(
                rails >= 2,
                "missing tracks dark={dark} expanded={expanded} count={rails}"
            );
        }
    }
}
