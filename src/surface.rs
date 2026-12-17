use super::{desktop, notifications, App, HeadsetTest, Theme};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Button, Color32, Context, FontData, FontDefinitions,
    FontFamily, FontId, Frame, Layout, Margin, Pos2, Rect, Response, RichText, Sense, Shape,
    Stroke, StrokeKind, TextStyle, Ui, WidgetInfo, WidgetType,
};

#[path = "guide.rs"]
mod guide;
#[path = "overlay.rs"]
mod overlay;
pub(crate) use guide::Guide;
pub(crate) use overlay::Overlay;
#[derive(Default)]
pub(super) struct PageMotion {
    last: Option<(usize, Option<usize>)>,
    start: Option<f64>,
}
impl PageMotion {
    fn progress(&mut self, key: (usize, Option<usize>), now: f64) -> f32 {
        if self.last.replace(key).is_some_and(|prior| prior != key) {
            self.start = Some(now);
        }
        let Some(start) = self.start else { return 1. };
        let t = ((now - start) / 0.24).clamp(0., 1.) as f32;
        if t >= 1. {
            self.start = None;
        }
        1. - (1. - t).powi(3)
    }
}
const PAGES: [&str; 6] = [
    "Overview",
    "Appearance",
    "Notifications",
    "Desktop",
    "About",
    "Diagnostics",
];
const DESCRIPTIONS: [&str; 6] = [
    "Live readings and performance history",
    "Make the dashboard feel at home in your setup",
    "Preview, send and manage alerts",
    "System tray and Windows startup",
    "Version, compatibility and local data",
    "Measure dashboard and tray performance on this PC",
];
const METRICS: [&str; 8] = [
    "CPU temperature",
    "GPU temperature",
    "CPU usage",
    "GPU usage",
    "RAM usage",
    "VRAM usage",
    "CPU package power",
    "GPU power",
];
pub(super) const ALL_GRAPHS: usize = 4;
fn graph_columns(width: f32, compact: bool, gap: f32) -> usize {
    if compact && width >= 4. * 184. + 3. * gap {
        4
    } else if width >= 2. * 184. + gap {
        2
    } else {
        1
    }
}
fn graph_values(i: usize, s: &super::hardware::Sample) -> [Option<f64>; 2] {
    match i {
        0 => [s.cpu_temp, s.gpu_temp],
        1 => [s.cpu, s.gpu],
        2 => [s.cpu_power, s.gpu_power],
        _ => [s.ram, s.vram],
    }
}
const GRAPH_NAMES: [&str; 4] = ["Temperature", "Usage", "Power", "Memory"];
const LEVELS: [&str; 4] = ["info", "success", "warning", "error"];

#[derive(Clone, Copy)]
pub(super) struct Palette {
    canvas: Color32,
    rail: Color32,
    surface: Color32,
    hover: Color32,
    border: Color32,
    ink: Color32,
    muted: Color32,
    accent: Color32,
    selected: Color32,
    active_ink: Color32,
    radius: u8,
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn mix(a: Color32, b: Color32, f: f32) -> Color32 {
    let ch = |x: u8, y: u8| ((1.0 - f) * f32::from(x) + f * f32::from(y)).round() as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

impl Palette {
    pub(crate) fn new(t: &Theme) -> Self {
        let (canvas, rail, surface, hover, border, ink, muted) = if t.dark {
            (
                [11, 12, 15],
                [14, 15, 18],
                [20, 21, 25],
                [30, 32, 39],
                [42, 44, 52],
                [242, 242, 246],
                [165, 170, 184],
            )
        } else {
            (
                [244, 245, 248],
                [236, 238, 244],
                [252, 252, 254],
                [226, 229, 238],
                [207, 211, 223],
                [28, 31, 39],
                [81, 88, 105],
            )
        };
        let accent = rgb(t.accent);
        let rail = rgb(rail);
        let ink = rgb(ink);
        Self {
            canvas: rgb(canvas),
            rail,
            surface: rgb(surface),
            hover: rgb(hover),
            border: rgb(border),
            ink,
            muted: rgb(muted),
            accent,
            selected: mix(rail, accent, 0.26),
            active_ink: mix(accent, ink, 0.64),
            radius: t.rounding,
        }
    }

    fn ink_on_accent(self) -> Color32 {
        fn linear(v: u8) -> f32 {
            let s = f32::from(v) / 255.0;
            if s < 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        let l = 0.2126 * linear(self.accent.r())
            + 0.7152 * linear(self.accent.g())
            + 0.0722 * linear(self.accent.b());
        if l > 0.179 {
            Color32::BLACK
        } else {
            Color32::WHITE
        }
    }
}

fn bold() -> FontFamily {
    FontFamily::Name("Companion Bold".into())
}

pub(super) fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "Noto Sans".into(),
        FontData::from_static(include_bytes!("NotoSans-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "Noto Sans Bold".into(),
        FontData::from_static(include_bytes!("NotoSans-Bold.ttf")).into(),
    );
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "Noto Sans".into());
    let mut fallbacks = proportional.clone();
    fallbacks.insert(0, "Noto Sans Bold".into());
    fonts.families.insert(bold(), fallbacks);
    ctx.set_fonts(fonts);
}

fn title(s: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(s.into())
        .font(FontId::new(size, bold()))
        .color(color)
}
fn small(s: impl Into<String>, p: Palette) -> RichText {
    RichText::new(s.into()).size(11.5).color(p.muted)
}
fn card(p: Palette) -> Frame {
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(p.radius)
        .inner_margin(Margin::same(12))
}
fn heading(ui: &mut Ui, caption: &str, p: Palette) {
    ui.add_space(5.0);
    ui.label(title(caption, 12.0, p.ink));
    ui.add_space(2.0);
}
fn info_tiles(ui: &mut Ui, p: Palette, items: &[(&str, &str, &str)]) {
    let cols = if ui.available_width() >= 660. {
        items.len().min(3)
    } else if ui.available_width() >= 420. {
        2
    } else {
        1
    };
    for chunk in items.chunks(cols) {
        ui.columns(chunk.len(), |cells| {
            for (cell, (label, value, hint)) in cells.iter_mut().zip(chunk) {
                card(p).show(cell, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.set_min_height(76.);
                    ui.label(small(*label, p));
                    ui.label(title(*value, 16., p.active_ink));
                    ui.label(small(*hint, p));
                });
            }
        });
    }
}
pub(super) fn row(
    ui: &mut Ui,
    p: Palette,
    label: &str,
    detail: &str,
    control: impl FnOnce(&mut Ui),
) {
    card(p)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let control_width = (ui.available_width() * 0.48).clamp(152., 420.);
                let text_width =
                    (ui.available_width() - control_width - ui.spacing().item_spacing.x).max(60.0);
                ui.allocate_ui_with_layout(
                    vec2(text_width, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_max_width(text_width);
                        ui.label(title(label, 12.5, p.ink));
                        if !detail.is_empty() {
                            ui.label(small(detail, p));
                        }
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().slider_width = (control_width - 76.).clamp(65., 335.);
                    control(ui);
                });
            });
        });
}
fn slider(ui: &mut Ui, p: Palette, slider: egui::Slider<'_>) {
    styled_slider(ui, p, slider);
}
fn styled_slider(ui: &mut Ui, p: Palette, slider: egui::Slider<'_>) -> Response {
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        v.slider_trailing_fill = true;
        v.selection.bg_fill = p.accent;
        let w = &mut v.widgets;
        w.inactive.bg_fill = mix(p.surface, p.ink, 0.34);
        w.inactive.bg_stroke = Stroke::new(1.8_f32, p.ink);
        w.hovered.bg_fill = p.ink;
        w.hovered.bg_stroke = Stroke::new(2_f32, p.accent);
        w.active.bg_fill = p.accent;
        w.active.bg_stroke = Stroke::new(2_f32, p.ink);
        ui.add(slider)
    })
    .inner
}
fn toggle(ui: &mut Ui, p: Palette, value: &mut bool, name: &str, enabled: bool) -> Response {
    let (r, mut response) = ui.allocate_exact_size(
        vec2(34.0, 20.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if response.clicked() && enabled {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, *value, name));
    let fill = if !enabled {
        p.border
    } else if *value {
        p.accent
    } else {
        p.hover
    };
    let outline = if response.has_focus() {
        p.active_ink
    } else {
        p.border
    };
    ui.painter().rect(
        r,
        10,
        fill,
        Stroke::new(1.0_f32, outline),
        StrokeKind::Inside,
    );
    ui.painter().circle_filled(
        pos2(
            if *value {
                r.right() - 10.0
            } else {
                r.left() + 10.0
            },
            r.center().y,
        ),
        6.0,
        if *value && enabled {
            p.ink_on_accent()
        } else {
            p.muted
        },
    );
    response
}
fn transport_chip(ui: &mut Ui, p: Palette, live: bool) -> Response {
    let label = if live {
        "VR sending on"
    } else {
        "Local dashboard"
    };
    let (rect, r) = ui.allocate_exact_size(vec2(146., 26.), Sense::click());
    r.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, live, label));
    let hot = ui
        .ctx()
        .animate_bool_with_time(r.id.with("hot"), r.hovered() || r.has_focus(), 0.14);
    let on = ui
        .ctx()
        .animate_bool_with_time(r.id.with("live"), live, 0.18);
    let mix = |a: Color32, b: Color32, t: f32| {
        Color32::from(egui::Rgba::from(a) * (1. - t) + egui::Rgba::from(b) * t)
    };
    let paint = ui.painter();
    paint.rect(
        rect,
        10.,
        mix(p.hover, p.selected, on.max(hot * 0.6)),
        Stroke::new(1_f32, mix(p.border, p.active_ink, hot)),
        StrokeKind::Inside,
    );
    paint.text(
        rect.left_center() + vec2(9., 0.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.),
        mix(p.ink, p.active_ink, on),
    );
    let c = rect.right_center() - vec2(21., 0.);
    paint.rect_filled(
        Rect::from_center_size(c, vec2(26., 14.)),
        7.,
        mix(p.muted, p.active_ink, on),
    );
    paint.circle_filled(c + vec2(12. * on - 6., 0.), 5., p.surface);
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if live {
            "Switch to Local. Future messages stay on this PC."
        } else {
            "Switch to VR. Enabled alerts and new messages can go to Refract."
        })
}
fn toast_alpha(age: f32, left: f32) -> f32 {
    let t = (age / 0.24).min(left / 0.32).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn primary(ui: &mut Ui, p: Palette, label: &str, enabled: bool) -> Response {
    ui.add_enabled(
        enabled,
        Button::new(title(label, 12.0, p.ink_on_accent()))
            .fill(p.accent)
            .corner_radius(p.radius.min(7))
            .min_size(vec2(68.0, 30.0)),
    )
}
fn metric_button(ui: &mut Ui, p: Palette, label: &str, selected: &mut bool) -> Response {
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::click());
    if response.clicked() {
        *selected = !*selected;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *selected, label));
    let amount = ui
        .ctx()
        .animate_bool_with_time(response.id.with("metric"), *selected, 0.15);
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.1);
    let fill = mix(p.rail, p.selected, amount);
    let edge = mix(p.border, p.accent, 0.50 * amount);
    let ink = mix(p.muted, p.active_ink, amount);
    let pressed = response.is_pointer_button_down_on();
    ui.painter().rect(
        rect,
        p.radius.min(6),
        mix(fill, p.ink, if pressed { 0.12 } else { 0.055 * hover }),
        Stroke::new(
            1.0_f32,
            if response.has_focus() {
                p.active_ink
            } else {
                mix(edge, p.active_ink, 0.32 * hover)
            },
        ),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::new(12., bold()),
        mix(ink, p.ink, hover),
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if *selected {
            "Hide from Overview"
        } else {
            "Show on Overview"
        })
}
fn choice(ui: &mut Ui, p: Palette, label: &str, selected: bool) -> Response {
    ui.add(
        Button::new(RichText::new(label).size(12.0).color(if selected {
            p.active_ink
        } else {
            p.muted
        }))
        .fill(if selected { p.selected } else { p.rail })
        .corner_radius(p.radius.min(6))
        .stroke(Stroke::new(
            1.0_f32,
            if selected { p.selected } else { p.border },
        ))
        .min_size(vec2(46.0, 26.0)),
    )
}
fn feedback(ui: &mut Ui, p: Palette, text: &str) {
    if !text.is_empty() {
        ui.add_space(4.0);
        ui.label(small(text, p));
    }
}

fn glyph(ui: &Ui, i: usize, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.65_f32, color);
    let at = |x, y| center + vec2(x, y);
    let line = |a, b| {
        p.line_segment([a, b], s);
    };
    match i {
        0 => {
            p.add(Shape::line(
                vec![
                    at(-9., 0.),
                    at(-5., 0.),
                    at(-2., -6.),
                    at(2., 6.),
                    at(5., 0.),
                    at(9., 0.),
                ],
                s,
            ));
        }
        1 => {
            let outline = [
                at(-7., 3.),
                at(3., -7.),
                at(7., -3.),
                at(-3., 7.),
                at(-7., 7.),
            ];
            p.add(Shape::closed_line(outline.to_vec(), s));
            line(at(0., -4.), at(4., 0.));
        }
        2 => {
            p.add(Shape::line(
                vec![
                    at(-8., 5.),
                    at(-6., 2.),
                    at(-6., -2.),
                    at(-5., -6.),
                    at(-2., -8.),
                    at(2., -8.),
                    at(5., -6.),
                    at(6., -2.),
                    at(6., 2.),
                    at(8., 5.),
                    at(-8., 5.),
                ],
                s,
            ));
            line(at(-2., 8.), at(2., 8.));
        }
        3 => {
            p.rect_stroke(
                Rect::from_center_size(at(0., -2.), vec2(17., 12.)),
                2,
                s,
                StrokeKind::Middle,
            );
            line(at(0., 4.), at(0., 8.));
            line(at(-4., 8.), at(4., 8.));
        }
        5 => {
            for (x, y) in [(-7., 2.), (0., -7.), (7., -2.)] {
                line(at(x, 8.), at(x, y));
            }
        }
        _ => {
            p.circle_stroke(center, 8., s);
            p.circle_filled(at(0., -3.6), 1., color);
            line(at(0., -0.5), at(0., 4.));
        }
    }
}
const RAIL: f32 = 53.;
const EXTENSION: f32 = 136.;

fn rail_button(
    ui: &mut Ui,
    p: Palette,
    index: usize,
    active: bool,
    r: Rect,
    fade: f32,
) -> Response {
    let response = ui.interact(r, ui.id().with(index), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, active, PAGES[index]));
    if active || response.hovered() || response.has_focus() {
        ui.painter().rect(
            r,
            p.radius.min(8),
            if active { p.selected } else { p.hover },
            if response.has_focus() {
                Stroke::new(1.0_f32, p.active_ink)
            } else {
                Stroke::NONE
            },
            StrokeKind::Inside,
        );
    }
    if active {
        ui.painter().rect_filled(
            Rect::from_center_size(r.left_center() + vec2(1.5, 0.), vec2(3., 15.)),
            2,
            p.accent,
        );
    }
    glyph(
        ui,
        index,
        r.left_center() + vec2(19., 0.),
        if active { p.active_ink } else { p.muted },
    );
    if fade > 0. {
        let col = if active { p.active_ink } else { p.ink };
        ui.painter().with_clip_rect(r.shrink(3.)).text(
            r.left_center() + vec2(39. + 6. * fade, 0.),
            Align2::LEFT_CENTER,
            PAGES[index],
            FontId::new(
                13.,
                if active {
                    bold()
                } else {
                    FontFamily::Proportional
                },
            ),
            col.gamma_multiply(fade),
        );
    }
    response
}

fn navigation(ctx: &Context, p: Palette, base: Rect, page: &mut usize) -> f32 {
    let id = egui::Id::new("refract-drawer");
    let previous = ctx.data(|data| data.get_temp::<f32>(id)).unwrap_or(0.);
    let height = 36_f32.min(((base.height() - 18. - 20.) / 6.).max(16.));
    let row = |i: usize, extra: f32| {
        let y = if i == 5 {
            base.bottom() - 9. - height
        } else {
            base.top() + 9. + i as f32 * (height + 4.)
        };
        Rect::from_min_size(pos2(base.left() + 7., y), vec2(38. + extra, height))
    };
    let hovered = ctx.input(|i| {
        i.pointer.hover_pos().is_some_and(|pt| {
            (previous > 0.
                && Rect::from_min_size(base.min, vec2(RAIL + previous * EXTENSION, base.height()))
                    .contains(pt))
                || (!i.pointer.any_down() && (0..6).any(|n| row(n, 0.).contains(pt)))
        })
    });
    let t = ctx.animate_bool_with_time(id.with("motion"), hovered, 0.20);
    let eased = t * t * (3. - 2. * t);
    ctx.data_mut(|data| data.insert_temp(id, eased));
    let size = vec2(RAIL + EXTENSION * eased, base.height());
    let fade = ((eased - 0.32) / 0.68).clamp(0., 1.);
    egui::Area::new(id)
        .order(egui::Order::Middle)
        .fixed_pos(base.min)
        .movable(false)
        .constrain(false)
        .fade_in(false)
        .sense(Sense::hover())
        .default_size(size)
        .show(ctx, |ui| {
            ui.set_max_size(size);
            ui.set_min_size(size);
            let panel = Rect::from_min_size(base.min, size);
            ui.set_clip_rect(panel);
            ui.painter().rect_filled(panel, 0., p.rail);
            if eased > 0. {
                ui.painter().line_segment(
                    [panel.right_top(), panel.right_bottom()],
                    Stroke::new(1_f32, p.border.gamma_multiply(eased)),
                );
            }
            for (n, index) in [0, 1, 2, 3, 5, 4].into_iter().enumerate() {
                if rail_button(
                    ui,
                    p,
                    index,
                    *page == index,
                    row(n, eased * EXTENSION),
                    fade,
                )
                .clicked()
                {
                    *page = index;
                }
            }
        });
    eased
}

impl App {
    pub(super) fn draw_surface(&mut self, ctx: &Context, headset: bool) {
        if self.updates.welcome {
            self.guide.updated = true;
        }
        let prior_status = self.status.clone();
        let before = (
            self.theme.clone(),
            self.cpu_limit,
            self.gpu_limit,
            self.alerts,
            self.live,
        );
        let t = &self.theme;
        let p = Palette::new(t);
        let key = (
            t.dark,
            t.accent,
            t.rounding,
            t.compact,
            t.spacing.to_bits(),
            t.scale.to_bits(),
        );
        if self.applied_style != Some(key) {
            let mut s = egui::Style {
                visuals: if t.dark {
                    egui::Visuals::dark()
                } else {
                    egui::Visuals::light()
                },
                ..Default::default()
            };
            s.visuals.panel_fill = p.canvas;
            s.visuals.window_fill = p.surface;
            s.visuals.extreme_bg_color = p.rail;
            s.visuals.override_text_color = Some(p.ink);
            s.visuals.hyperlink_color = p.active_ink;
            s.visuals.selection.bg_fill = p.selected;
            s.visuals.selection.stroke = Stroke::new(1.0_f32, p.active_ink);
            let w = &mut s.visuals.widgets;
            w.inactive.bg_fill = p.surface;
            w.inactive.weak_bg_fill = p.surface;
            w.hovered.bg_fill = p.hover;
            w.hovered.weak_bg_fill = p.hover;
            w.active.bg_fill = p.selected;
            w.active.weak_bg_fill = p.selected;
            for widget in [
                &mut w.noninteractive,
                &mut w.inactive,
                &mut w.hovered,
                &mut w.active,
                &mut w.open,
            ] {
                widget.corner_radius = egui::CornerRadius::same(t.rounding.min(12));
                widget.bg_stroke = Stroke::new(1.0_f32, p.border);
                widget.fg_stroke = Stroke::new(1.0_f32, p.ink);
            }
            s.spacing.interact_size.y = 27.0;
            s.spacing.item_spacing = vec2(
                t.spacing * 0.83,
                if t.compact {
                    t.spacing * 0.46
                } else {
                    t.spacing * 0.7
                },
            );
            s.spacing.slider_width = 120.0;
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(13.0));
            s.text_styles
                .insert(TextStyle::Button, FontId::proportional(12.5));
            ctx.set_style(s);
            ctx.set_zoom_factor(t.scale);
            self.applied_style = Some(key);
        }
        if self.bench.running() {
            self.guide.splash = false;
        }
        if (!headset && self.guide.launch(ctx, p)) || (!self.bench.running() && self.preview_tour(ctx, p)) {
            return;
        }
        if self.bench.running() || self.page != 2 {
            self.guide.demo = None;
            self.overlay.expanded = false;
        }
        if let Some(mut demo) = self.guide.demo.take() {
            // Keep every playback and layout change local to the demonstration.
            std::mem::swap(&mut self.overlay, &mut demo);
            egui::CentralPanel::default()
                .frame(Frame::new().fill(p.canvas).inner_margin(Margin::same(12)))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("tour-demo")
                        .show(ui, |ui| self.draw_scene(ui, p, true));
                });
            std::mem::swap(&mut self.overlay, &mut demo);
            if demo.expanded {
                self.guide.demo = Some(demo);
            } else {
                ctx.request_repaint();
            }
            return;
        }
        if self.overlay.expanded {
            egui::CentralPanel::default()
                .frame(Frame::new().fill(p.canvas).inner_margin(Margin::same(12)))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.overlay_panel(ui, p));
                });
            return;
        }
        egui::TopBottomPanel::top("companion-chrome")
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(p.rail)
                    .inner_margin(Margin::symmetric(13, 7)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(23., 23.), Sense::hover());
                    ui.painter().rect_filled(r, 6, p.selected);
                    let c = r.center();
                    ui.painter().add(Shape::closed_line(
                        vec![c + vec2(0., -7.), c + vec2(7., 5.), c + vec2(-6., 5.)],
                        Stroke::new(1.4_f32, p.active_ink),
                    ));
                    ui.label(title("Refract Companion", 13.5, p.ink));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if transport_chip(ui, p, self.live).clicked() {
                            self.live = !self.live;
                        }
                        if self.guide.index().is_none()
                            && self.snapshot() != self.saved
                            && primary(ui, p, "Save changes", true).clicked()
                        {
                            self.save_preferences("Preferences saved");
                        }
                    });
                });
            });
        // Reserve only the icon strip so no page reflows during a transition.
        let base = egui::SidePanel::left("companion-rail")
            .exact_width(RAIL)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.rail))
            .show(ctx, |_| {})
            .response
            .rect;
        navigation(ctx, p, base, &mut self.page);
        self.guide.sync(self.page);
        let key = (self.page, self.guide.index());
        let now = ctx.input(|i| i.time);
        let progress = self.motion.progress(key, now);
        if progress < 1. {
            ctx.request_repaint();
        }
        let opacity = 0.22 + 0.78 * progress;
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.canvas).inner_margin(Margin::same(16)))
            .show(ctx, |ui| {
                if self.guide.index().is_some() && !self.bench.running() {
                    self.tour_card(ui, p, opacity);
                } else {
                    ui.set_opacity(opacity);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(title(PAGES[self.page], 24., p.ink));
                        if self.bench.running() && self.page != 5 {
                            if ui.button("Benchmark in progress").clicked() {
                                self.page = 5;
                            }
                        } else if self.page == 0
                            && primary(ui, p, "Run Full Benchmark", true).clicked()
                        {
                            self.page = 5;
                            if let Err(e) =
                                self.bench
                                    .start(ctx, &self.desktop, crate::bench::Plan::Full)
                            {
                                self.report(Err(e));
                            }
                        }
                    });
                    ui.label(small(DESCRIPTIONS[self.page], p));
                }
                // A tour button can change page or step after the header was painted.
                // Start the body immediately to avoid a one-frame flash of the new page.
                let body = self.motion.progress((self.page, self.guide.index()), now);
                if body < 1. {
                    ctx.request_repaint();
                }
                ui.set_opacity(0.22 + 0.78 * body);
                ui.add_space(8. + 10. * (1. - body));
                egui::ScrollArea::vertical()
                    .id_salt(("companion-page", self.page, self.guide.index()))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(step) = self.guide.index() {
                            self.guide.anchor(ui, step);
                        }
                        match self.page {
                            0 => self.overview(ui, p),
                            1 => self.appearance(ui, p),
                            2 => self.notification_page(ui, p),
                            3 => self.desktop_page(ui, p, ctx),
                            5 => self.diagnostics(ui, p),
                            _ => self.about(ui, p),
                        }
                    });
            });

        let after = (
            &self.theme,
            self.cpu_limit,
            self.gpu_limit,
            self.alerts,
            self.live,
        );
        if self.page != 1 {
            self.replacement = None;
        }
        if before.3 != after.3 || before.4 != after.4 {
            let mut stored = super::load();
            stored.live_transport = self.live;
            stored.temperature_alerts = self.alerts;
            self.theme.live_transport = self.live;
            self.theme.temperature_alerts = self.alerts;
            self.last_alert = [None; 2];
            let result = if self.saved.live_transport == self.live
                && self.saved.temperature_alerts == self.alerts
            {
                Ok(())
            } else {
                super::save(&stored)
            };
            if result.is_ok() {
                self.saved.live_transport = self.live;
                self.saved.temperature_alerts = self.alerts;
            }
            self.toast(
                if self.live {
                    "Live transport on"
                } else {
                    "Simulation mode"
                }
                .to_owned()
                    + if self.alerts {
                        " · Temperature alerts on"
                    } else {
                        " · Temperature alerts off"
                    },
                false,
            );
            if let Err(e) = result {
                self.report(Err(format!("Could not save alert switches: {e}")));
            }
        } else if self.page != 3
            && !(self.page == 0 && before.0.graph != self.theme.graph)
            && (&before.0, before.1, before.2) != (after.0, after.1, after.2)
            && self.status == prior_status
        {
            self.toast("Preferences changed · Save to keep", false);
        }
        let now = std::time::Instant::now();
        if !self.bench.running() && self.guide.index().is_none() {
            let safe = self.snapshot() == self.saved && self.pending.is_none();
            self.updates.popup(ctx, safe);
        }
        self.toasts.retain(|t| t.3 > now);
        let mut bottom = 14.;
        for (message, error, start, end) in self.toasts.iter().rev() {
            let left = end.saturating_duration_since(now);
            let alpha = toast_alpha(
                now.saturating_duration_since(*start).as_secs_f32(),
                left.as_secs_f32(),
            );
            ctx.request_repaint_after(if alpha < 1. {
                std::time::Duration::from_millis(16)
            } else {
                left.saturating_sub(std::time::Duration::from_millis(320))
            });
            let area = egui::Area::new(egui::Id::new(("desktop feedback", message, error)))
                .order(egui::Order::Foreground)
                .interactable(false)
                .fade_in(false)
                .anchor(
                    Align2::RIGHT_BOTTOM,
                    vec2(-14., -bottom + 12. * (1. - alpha)),
                )
                .show(ctx, |ui| {
                    ui.multiply_opacity(alpha);
                    ui.set_width(292.);
                    let tint = if *error {
                        if self.theme.dark {
                            Color32::from_rgb(255, 125, 125)
                        } else {
                            Color32::from_rgb(181, 42, 59)
                        }
                    } else {
                        p.active_ink
                    };
                    card(p).stroke(Stroke::new(1_f32, tint)).show(ui, |ui| {
                        ui.set_width(258.);
                        ui.label(title(if *error { "Error" } else { "Companion" }, 12., tint));
                        ui.label(RichText::new(message).color(p.ink));
                    });
                });
            bottom += (area.response.rect.height() + 7.) * alpha;
        }
    }

    #[cfg(windows)]
    fn cpu_access_button(&self, ui: &mut Ui, p: Palette, id: eframe::egui::Id, now: f64) {
        let waiting = self.sample.libre_status == "Waiting for Windows approval";
        let queued = ui.data(|d| d.get_temp::<f64>(id)).is_some_and(|start| now - start < 2.5);
        let label = if waiting { "Waiting for Windows approval" }
            else if queued { "Requesting access..." } else { "Enable CPU monitoring" };
        if primary(ui, p, label, !waiting && !queued).clicked() {
            crate::hardware::libre::request_access();
            ui.data_mut(|d| d.insert_temp(id, now));
        }
        if waiting || queued { ui.ctx().request_repaint_after(std::time::Duration::from_millis(250)); }
    }

    fn cpu_setup(&self, ui: &mut Ui, p: Palette) {
        let s = &self.sample;
        let source = |i: usize, value: Option<f64>| {
            if value.is_none() {
                "Unavailable"
            } else if s.libre_cpu[i] {
                "LibreHardwareMonitor"
            } else if s.native_cpu[i] {
                if i == 0 {
                    "Windows zone"
                } else {
                    "Windows meter"
                }
            } else {
                "HWiNFO64"
            }
        };
        let t = source(0, s.cpu_temp);
        let w = source(1, s.cpu_power);
        let id = ui.make_persistent_id("cpu-walkthrough");
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let mut state = ctx.data(|d| d.get_temp::<(usize, f64)>(id));
        ui.horizontal_wrapped(|ui| {
            if choice(ui, p, "CPU sensor setup", state.is_some()).clicked() {
                state = Some((0, now));
                ctx.data_mut(|d| d.remove::<Vec<usize>>(id.with("visited")));
            }
            ui.label(small(
                format!("Temperature   {t}     /     Package power   {w}"),
                p,
            ));
        });
        let Some((step, start)) = state else {
            #[cfg(windows)]
            if crate::hardware::libre::offer_access(
                &s.libre_detail, s.libre_status, s.elevated_reader,
                s.cpu_temp.is_some() && s.cpu_power.is_some(),
            ) {
                row(ui, p, "CPU reader needs Windows permission",
                    "Approve CompanionSensors on your Windows desktop. Only the reader gets permission, until you exit Companion.", |ui| {
                    self.cpu_access_button(ui, p, id.with("requested"), now);
                });
                if s.libre_status == "Request cancelled" {
                    ui.label(small("No access was granted. You can try again or use CPU sensor setup for alternatives.", p));
                }
            }
            return;
        };
        // 0 = chooser, 1..5 = HWiNFO64, 11..15 = LibreHardwareMonitor.
        let libre = step >= 11;
        let page = step % 10;
        let closing = step == 6 || step == 16;
        let result = page >= 5;
        let provider = if libre {
            "LibreHardwareMonitor"
        } else {
            "HWiNFO64"
        };
        if !libre && page > 0 && !closing {
            crate::hardware::verify_hw();
        }
        let values = if step == 0 {
            [s.cpu_temp, s.cpu_power]
        } else if libre {
            [
                s.cpu_temp.filter(|_| s.libre_cpu[0]),
                s.cpu_power.filter(|_| s.libre_cpu[1]),
            ]
        } else {
            s.hw_check
        };
        let ready = values.iter().all(Option::is_some);
        let installed = s.libre_detail.contains("started (problem 0)");
        let denied = s.libre_detail.starts_with("Admin no |")
            && s.libre_detail.contains("Access denied (5)");
        let waiting = s.libre_status == "Waiting for Windows approval";
        let shortcut = installed || denied || s.libre_detail.contains("Access OK");
        let elapsed = (now - start) as f32;
        let phase = (elapsed
            / if closing {
                0.32
            } else if step == 0 || result {
                0.62
            } else {
                0.32
            })
        .clamp(0., 1.);
        if closing && phase >= 1. {
            ctx.data_mut(|d| d.remove::<(usize, f64)>(id));
            return;
        }
        let ease = 1. - (1. - phase).powi(3);
        let fade = if closing {
            1. - phase * phase
        } else {
            0.08 + 0.92 * ease
        };
        if phase < 1. {
            ctx.request_repaint();
        }
        let mut next = step;
        let mut backward = false;
        let screen = ctx.screen_rect();
        let modal=egui::Modal::new(id.with("panel"))
        .frame(card(p).inner_margin(Margin::same(18)).stroke(Stroke::new(1_f32,p.border)))
        .backdrop_color(Color32::from_black_alpha((160.*if closing || step==0{fade}else{1.}) as u8))
        .show(&ctx,|ui|{
            ui.set_width((screen.width()-72.).clamp(190.,495.));
            let body_h=(screen.height()-182.).clamp(90.,365.);
            ui.set_height(body_h+90.);
            egui::ScrollArea::vertical().max_height(body_h).auto_shrink([false,false]).id_salt(("guide",step)).show(ui,|ui|{
            let final_step=result;
            let heading=match step{
                0=>"Choose your CPU guide",
                1=>"Open HWiNFO64",
                2=>"Find the main settings",
                3=>"Enable shared memory",
                4=>"Start sensor monitoring",
                11=>"Check the built-in reader",
                12 if shortcut=>"PawnIO is available",
                12=>"Set up PawnIO",
                13=>"Check driver access",
                14=>"Allow CPU monitoring",
                _ if ready=>"Both readings verified",
                _ if values.iter().any(Option::is_some)=>"One reading available",
                _=>"Waiting for readings",
            };
            ui.set_opacity(fade);
            ui.add_space(6.);
            ui.vertical_centered(|ui|{
                let (r,_)=ui.allocate_exact_size(vec2(58.,58.),Sense::hover());
                let c=r.center();
                let tint=if final_step && ready{rgb([39,188,140])}else{p.accent};
                ui.painter().circle_filled(c,27.*(0.80+0.2*fade),mix(p.surface,tint,0.16));
                ui.painter().circle_stroke(c,22.,Stroke::new(1.6_f32,tint));
                if ready && final_step{
                    ui.painter().add(Shape::line(vec![c+vec2(-10.,0.),c+vec2(-3.,7.),c+vec2(11.,-8.)],Stroke::new(3_f32,tint)));
                }else{
                    ui.painter().text(c,Align2::CENTER_CENTER,if step==0 || final_step{"CPU".into()}else{page.to_string()},FontId::new(14.,bold()),p.active_ink);
                }
                ui.label(title(heading,19.,p.ink));
                if step!=0{ui.label(small(format!("{provider}   /   Step {} of 5",page.min(5)),p));}
            });
            ui.add_space(6.);
            if step!=0 {
                ui.add(egui::ProgressBar::new(if final_step{1.}else{((page-1) as f32+ease)/5.}).fill(p.accent).desired_height(4.).animate(false));
            }
            ui.add_space(8.);
            if result{
            for (label,value,unit,provider) in [("Temperature",values[0],"°C",if step==0{t}else{provider}),("Package power",values[1],"W",if step==0{w}else{provider})]{
                Frame::new().fill(p.rail).corner_radius(p.radius.min(8)).inner_margin(Margin::same(9)).show(ui,|ui|{
                    ui.set_min_width(ui.available_width());
                    ui.horizontal_wrapped(|ui|{
                        ui.label(title(label,12.5,p.ink));
                        ui.label(small(provider,p));
                        ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                            ui.label(title(value.map(|x|format!("{x:.1} {unit}")).unwrap_or_else(||"Waiting".into()),13.,p.active_ink));
                        });
                    });
                });
            }
            ui.add_space(6.);
            }
            let text_top=ui.cursor().top();
            match step{
                0=>{
                    ui.label(small("Choose one setup path. Switching guides leaves your monitoring settings unchanged.",p));
                    for (name,detail,target) in [
                        ("LibreHardwareMonitor","Recommended   /   Built into Companion. Check PawnIO and grant access to the CPU reader.",11),
                        ("HWiNFO64","Alternative   /   Share sensor readings from HWiNFO64 while it runs in the tray.",1)]{
                        ui.add_space(4.);
                        if ui.add_sized([ui.available_width(),33.],Button::new(title(name,13.,p.active_ink)).fill(p.selected).corner_radius(p.radius.min(7))).clicked(){next=target;}
                        ui.label(small(detail,p));
                    }
                    ui.separator();
                    ui.label(small(format!("Current sources   /   Temperature   {t}   /   Power   {w}"),p));
                }
                11=>{
                    ui.label(title("LibreHardwareMonitor is included",14.,p.active_ink));
                    ui.label("Start Companion normally. You do not need to download LibreHardwareMonitor or keep its desktop app open.");
                    ui.label(small("The reader checks CPU temperature and package power. CPU usage works independently.",p));
                    ui.separator();
                    ui.label(if ready{"Both readings are already working. You can go straight to verification."}else if shortcut{"PawnIO was detected. Continue to the access check. No reinstall is needed."}else{"Next, check whether your PC needs the standard PawnIO driver."});
                }
                12=>{
                    if shortcut{
                        ui.label("The reader can see PawnIO. Keep your existing installation and continue to the access check.");
                    }else{
                        ui.label("1. Open the official PawnIO website below and choose Download Now.");
                        ui.hyperlink_to("Open PawnIO website","https://pawnio.eu/");
                        ui.label("2. Run the downloaded installer. Approve the installation if you recognise the publisher and requested it.");
                        ui.label("3. Leave Install unrestricted edition (FOR DEVELOPERS) unticked. Complete the standard installation, then return here.");
                        ui.label(small("Already installed? Continue to the next step to check again. Companion does not install the driver.",p));
                    }
                }
                13=>{
                    ui.label(title(if ready{"Sensor access confirmed"}else if denied{"Windows permission needed"}else if installed{"PawnIO is running"}else{"Check the reader again"},14.,p.active_ink));
                    ui.label(if denied{"Windows denied access. Choose Next to request permission for the CPU reader."}else if ready{"You can verify the readings now. No extra permission is needed."}else{"After installing PawnIO, click Check again. Wait up to ten seconds for the reader to refresh."});
                    ui.label(small(&s.libre_detail[..],p));
                    #[cfg(windows)]
                    if !s.elevated_reader && !ready && ui.button("Check again").clicked(){crate::hardware::libre::retry();ui.data_mut(|d|d.insert_temp(id.with("retry"),now));}
                    if ui.data(|d|d.get_temp::<f64>(id.with("retry"))).is_some_and(|start|now-start<2.){ui.label("Checking driver...");}
                    if !ready && !shortcut && ui.button("Show installation steps").clicked(){next=12;}
                }
                14=>{
                    if waiting{ui.label("Look for the Windows permission prompt for CompanionSensors. Your dashboard stays open.");}
                    else if denied{
                        ui.label("1. Choose Enable CPU monitoring below.");
                        ui.label("2. In the Windows prompt, check that the request is for CompanionSensors. Choose Yes to allow the CPU reader to run as administrator.");
                        ui.label("3. Return here and choose Check readings. Allow up to ten seconds.");
                        ui.label(small("Only the reader gets permission. It lasts until you exit Companion or return to standard access. Choosing No leaves the other providers available.",p));
                        if s.libre_status=="Request cancelled"{ui.label("Request cancelled. Try again or choose the HWiNFO64 guide.");}
                    }else if ready||s.libre_detail.contains("Access OK"){
                        ui.label("The reader already has access. No Windows prompt is needed. Choose Check readings.");
                    }else{
                        ui.label("No permission request is available yet. Go Back and choose Check again. If the driver is missing, follow the installation steps first.");
                    }
                }
                1=>{
                    ui.label("Already installed? Open HWiNFO64 below or from the tray. If you use the portable version, open HWiNFO64.exe from its extracted folder.");
                    ui.label(small("First time? Open Official download, choose Installer for Windows, run the installer and open HWiNFO64. Leave the launch screen open for the next step.",p));
                                ui.horizontal_wrapped(|ui|{
                #[cfg(windows)]
                if let Some(exe)=std::env::var_os("ProgramFiles").map(std::path::PathBuf::from).map(|d|d.join("HWiNFO64").join("HWiNFO64.EXE")).filter(|f|f.is_file()){
                    if primary(ui,p,"Open HWiNFO64",true).clicked(){
                        use std::os::windows::ffi::OsStrExt;
                        let path:Vec<_>=exe.as_os_str().encode_wide().chain(Some(0)).collect();
                        let null=std::ptr::null();
                        let code=unsafe{windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(),null,path.as_ptr(),null,null,1)};
                        ui.data_mut(|d|d.insert_temp(id.with("error"),code as isize<=32));
                    }
                }
                ui.hyperlink_to("Official download","https://www.hwinfo.com/download/");
            });
            if ui.data(|d|d.get_temp::<bool>(id.with("error"))==Some(true)){ui.label("Could not open HWiNFO64. Start it manually from Windows.");}

                }
                2=>{ui.label("On the launch screen, choose Settings. If the main window is already open, choose Program > Settings.");ui.label(small("The gear in the Sensors window opens a different set of options.",p));}
                3=>{ui.label("In General / User Interface, tick Shared Memory Support. Choose OK to apply the change.");ui.label(small("This lets Companion read the sensor values while HWiNFO64 is running.",p));}
                4=>{ui.label("Choose Sensors-only and Start, or open Sensors from the main window. Keep HWiNFO64 running in the tray.");ui.label(small("Companion checks for shared readings every two seconds. No restart needed.",p));}
                _ if ready=>{
                    ui.label(if libre{"LibreHardwareMonitor is reporting temperature and package power. No separate monitoring app is required."}else{"HWiNFO64 is sharing both readings. Keep it running in the tray. Overview still uses LibreHardwareMonitor or Windows first when available."});
                    ui.label(small("You can return to Overview. The source beside each reading shows what Companion is using.",p));
                }
                _ if libre=>{
                    ui.label(small(format!("{}   /   {}",s.libre_status,s.libre_detail),p));
                    ui.label(if denied{"Go back to allow CPU monitoring, or switch guides to use HWiNFO64."}else if waiting{"Respond to the Windows permission prompt. This check updates automatically."}else{"Allow ten seconds. If a value is still missing, recheck the driver or try the HWiNFO64 guide."});
                    if ui.button("Recheck driver").clicked(){next=13;}
                }
                _=>{
                    ui.label("Allow a few seconds. In HWiNFO64 Sensors, look for CPU Package or CPU (Tctl/Tdie) and CPU Package Power.");
                    ui.label(small("Check Shared Memory Support again if values are missing. Free editions may stop sharing after 12 hours.",p));
                    if ui.button("Review sharing settings").clicked(){next=3;}
                }
            }
            ui.add_space((text_top+110.-ui.cursor().top()).max(10.));
            });
            #[cfg(windows)]
            if step==14 || step==15 || (step==0 && s.elevated_reader) {
                if step!=0 && crate::hardware::libre::offer_access(&s.libre_detail, s.libre_status, s.elevated_reader, ready) {
                    self.cpu_access_button(ui, p, id.with("requested"), now);
                }else if s.libre_detail.starts_with("Admin yes |") && !s.libre_detail.contains("Access denied") && s.libre_cpu.iter().any(|x|*x) && s.elevated_reader
                    && ui.button("Return to standard access").clicked(){crate::hardware::libre::retry();}
            }
            ui.add_space(4.);
            if !closing{
                ui.horizontal_wrapped(|ui|{
                    if step!=0{
                        let (label,target)=match step{
                            11|13 if ready=>("Check readings",15),
                            11 if shortcut=>("Check access",13),
                            4|14=>("Check readings",step+1),
                            5|15=>("Back to Overview",step+1),
                            _=>("Next",step+1),
                        };
                        if primary(ui,p,label,!(step==14 && waiting)).clicked(){next=target;}
                        if ui.add(guide::tour_action(p,"Back",vec2(62.,30.))).clicked(){backward=true;
                            next=ctx.data_mut(|d|d.get_temp_mut_or_default::<Vec<usize>>(id.with("visited")).pop().unwrap_or(0));}
                        if ui.button("Switch guide").clicked(){next=0;}
                    }
                    if step==0 || result{
                        let copied=ui.data(|d|d.get_temp::<f64>(id.with("copied"))).is_some_and(|start|now-start<2.);
                        if ui.button(if copied{"Copied"}else{"Copy diagnostics"}).clicked(){
                            ctx.copy_text(format!("Companion {} / LHM 0.9.6 / {} / {} / Temperature {} / Power {} / Guide {} / Readings {:?}",env!("CARGO_PKG_VERSION"),s.libre_status,s.libre_detail,t,w,if step==0{"Overview"}else{provider},values));
                            ui.data_mut(|d|d.insert_temp(id.with("copied"),now));
                        }
                    }
                    if !result && ui.button("Close").clicked(){next=7;}
                });
            }
        });
        if next != step && !backward {
            ctx.data_mut(|data| {
                let history = data.get_temp_mut_or_default::<Vec<usize>>(id.with("visited"));
                if next == 0 || next == 7 || next % 10 == 6 {
                    history.clear();
                } else if let Some(index) = history.iter().position(|n| *n == next) {
                    history.truncate(index);
                } else {
                    history.push(step);
                }
            });
        }
        if modal.should_close() || next == 7 {
            ctx.data_mut(|d| d.remove::<(usize, f64)>(id));
        } else {
            ctx.data_mut(|d| {
                d.insert_temp(
                    id,
                    if next == step {
                        (step, start)
                    } else {
                        (next, now)
                    },
                )
            });
        }
        if next != step {
            ctx.request_repaint();
        }
    }

    fn overview(&mut self, ui: &mut Ui, p: Palette) {
        let s = &self.sample;
        let mut vals = [
            s.cpu_temp,
            s.gpu_temp,
            s.cpu,
            s.gpu,
            s.ram,
            s.vram,
            s.cpu_power,
            s.gpu_power,
        ];
        let mut units = ["°C", "°C", "%", "%", "%", "%", "W", "W"];
        if self.theme.memory_used {
            vals[4..6].copy_from_slice(&s.used_gib);
            units[4..6].fill("GiB");
        }
        let shown: Vec<_> = (0..8).filter(|&i| self.theme.visible[i]).collect();
        let cols = if ui.available_width() >= 650. {
            4
        } else if ui.available_width() >= 340. {
            2
        } else {
            1
        };
        for group in shown.chunks(cols) {
            ui.columns(cols, |uis| {
                for (&i, ui) in group.iter().zip(uis.iter_mut()) {
                    card(p).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.set_min_height(if self.theme.compact { 36. } else { 46. });
                        ui.label(small(METRICS[i], p));
                        ui.label(title(
                            vals[i]
                                .map(|v| format!("{v:.1} {}", units[i]))
                                .unwrap_or_else(|| "—".into()),
                            20.,
                            p.ink,
                        ));
                    });
                }
            });
        }
        if shown.is_empty() {
            ui.label(small("Enable metric cards in Appearance.", p));
        }
        ui.add_space(if self.theme.compact { 2. } else { 8. });
        self.cpu_setup(ui, p);
        let mut selected = self.theme.graph;
        ui.horizontal_wrapped(|ui| {
            ui.label(title("Sensor history", 14., p.ink));
            for i in [ALL_GRAPHS, 0, 1, 2, 3] {
                let name = GRAPH_NAMES.get(i).copied().unwrap_or("All graphs");
                if choice(ui, p, name, self.theme.graph == i).clicked() {
                    selected = i;
                }
            }
        });
        if self.theme.graph == ALL_GRAPHS {
            let columns = graph_columns(
                ui.available_width(),
                self.theme.compact,
                ui.spacing().item_spacing.x,
            );
            for group in (0..4).collect::<Vec<_>>().chunks(columns) {
                ui.columns(columns, |cells| {
                    for (cell, &i) in cells.iter_mut().zip(group) {
                        if self.graph_card(cell, p, i, true) {
                            selected = i;
                        }
                    }
                });
            }
        } else {
            self.graph_card(ui, p, self.theme.graph, false);
        }
        if selected != self.theme.graph {
            self.theme.graph = selected;
            let mut saved = super::load();
            saved.graph = selected;
            if let Err(e) = super::save(&saved) {
                self.report(Err(format!("Could not remember graph view: {e}")));
            } else {
                self.saved.graph = selected;
            }
            ui.ctx().request_repaint();
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(small(
                format!("{} samples  /  every 2 s", self.history.len()),
                p,
            ));
            if ui
                .add_enabled(!self.history.is_empty(), Button::new("Export sensor CSV"))
                .on_hover_text("Save all eight sensor series to the exports folder.")
                .clicked()
            {
                self.report(
                    desktop::export(&self.history)
                        .map(|v| format!("Exported: {}", v.display()))
                        .map_err(|e| format!("CSV export failed: {e}")),
                );
            }
            if ui
                .add_enabled(!self.history.is_empty(), Button::new("Clear graph history"))
                .on_hover_text(
                    "Clear recent sensor samples only. Saved benchmarks and CSV files are kept.",
                )
                .clicked()
            {
                self.history.clear();
                self.report(Ok("Sensor history cleared".into()));
            }
        });
        ui.label(small(
            "CPU usage via Windows   /   NVIDIA sensors via NVML",
            p,
        ));
    }

    fn graph_card(&self, ui: &mut Ui, p: Palette, graph: usize, preview: bool) -> bool {
        let compact = preview && self.theme.compact;
        let height = if !preview {
            self.theme.graph_height
        } else if compact {
            76.
        } else {
            108.
        };
        let extra = (ui.ctx().screen_rect().height() - 660.).max(0.);
        let height = height
            + if preview {
                (extra * if compact { 0.35 } else { 0.42 }).min(190.)
            } else {
                0.
            };
        let pad = if compact { 8. } else { 12. };
        let interactive = preview && self.guide.index() != Some(1);
        let (r, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), height + pad * 2. + 44.),
            if interactive {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let hovered = interactive && (response.hovered() || response.has_focus());
        let paint = ui.painter_at(r);
        paint.rect(
            r,
            p.radius,
            if hovered { p.hover } else { p.surface },
            Stroke::new(1_f32, if hovered { p.active_ink } else { p.border }),
            StrokeKind::Inside,
        );
        let inner = r.shrink(pad);
        let used = graph == 3 && self.theme.memory_used;
        let get = |s: &super::hardware::Sample| {
            if used {
                s.used_gib
            } else {
                graph_values(graph, s)
            }
        };
        let unit = if used {
            "GiB"
        } else {
            ["°C", "%", "W", "%"][graph]
        };
        paint.text(
            inner.left_top(),
            Align2::LEFT_TOP,
            GRAPH_NAMES[graph],
            FontId::new(13., bold()),
            p.ink,
        );
        paint.text(
            inner.right_top(),
            Align2::RIGHT_TOP,
            unit,
            FontId::proportional(12.),
            p.muted,
        );
        let series = if graph == 3 {
            ["RAM", "VRAM"]
        } else {
            ["CPU", "GPU"]
        };
        let colors = [p.accent, rgb(self.theme.gpu_colour)];
        let values = self.history.back().map(get).unwrap_or_default();
        for k in 0..2 {
            let point = inner.min + vec2(4. + k as f32 * (inner.width() * 0.5).min(130.), 29.);
            paint.circle_filled(point, 3.5, colors[k]);
            let value = values[k]
                .map(|v| {
                    if used {
                        format!("{v:.1}")
                    } else {
                        format!("{v:.0}")
                    }
                })
                .unwrap_or_else(|| "-".to_owned());
            paint.text(
                point + vec2(8., 0.),
                Align2::LEFT_CENTER,
                format!("{} {}", series[k], value),
                FontId::proportional(11.),
                p.ink,
            );
        }
        if inner.width() > 320. && self.history.len() > 1 {
            paint.text(
                inner.right_top() + vec2(0., 29.),
                Align2::RIGHT_CENTER,
                format!("Last {} s", (self.history.len() - 1) * 2),
                FontId::proportional(11.),
                p.muted,
            );
        }
        let plot = Rect::from_min_max(inner.min + vec2(29., 49.), inner.max - vec2(3., 6.));

        let max = match graph {
            3 if used => {
                (self
                    .history
                    .iter()
                    .flat_map(get)
                    .flatten()
                    .fold(1.0_f64, f64::max)
                    * 1.1
                    / 4.)
                    .ceil()
                    * 4.
            }
            0 => 120.,
            2 => {
                self.history
                    .iter()
                    .flat_map(get)
                    .flatten()
                    .fold(100.0_f64, f64::max)
                    * 1.1
            }
            _ => 100.,
        };
        paint.rect_filled(plot, 4, p.rail);
        let ticks = if compact { 2 } else { 4 };
        for step in 0..=ticks {
            let f = step as f32 / ticks as f32;
            let y = egui::lerp(plot.bottom()..=plot.top(), f);
            paint.line_segment(
                [pos2(plot.left(), y), pos2(plot.right(), y)],
                Stroke::new(1_f32, p.border),
            );
            paint.text(
                pos2(plot.left() - 5., y),
                Align2::RIGHT_CENTER,
                format!("{:.0}", max * f as f64),
                FontId::proportional(10.),
                p.muted,
            );
        }
        let mut any = false;
        for (k, &color) in colors.iter().enumerate() {
            let mut prev = None;
            for (i, s) in self.history.iter().enumerate() {
                let point = get(s)[k].map(|v| {
                    pos2(
                        plot.left()
                            + plot.width() * i as f32
                                / self.history.len().saturating_sub(1).max(1) as f32,
                        plot.bottom() - plot.height() * (v / max).clamp(0., 1.) as f32,
                    )
                });
                if let Some(b) = point {
                    any = true;
                    if let Some(a) = prev {
                        paint.add(Shape::convex_polygon(
                            vec![a, b, pos2(b.x, plot.bottom()), pos2(a.x, plot.bottom())],
                            color.gamma_multiply(0.13),
                            Stroke::NONE,
                        ));
                        paint.line_segment([a, b], Stroke::new(1.6_f32, color));
                    } else {
                        paint.circle_filled(b, 2., color);
                    }
                }
                prev = point;
            }
        }
        if !any {
            paint.text(
                plot.center(),
                Align2::CENTER_CENTER,
                "No readings",
                FontId::proportional(11.),
                p.muted,
            );
        }
        if interactive {
            response
                .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, GRAPH_NAMES[graph]));
            return response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(format!("Expand {}", GRAPH_NAMES[graph]))
                .clicked();
        }
        false
    }

    fn appearance(&mut self, ui: &mut Ui, p: Palette) {
        if ui.available_width() >= 820. {
            ui.columns(2, |cells| {
                self.interface_controls(&mut cells[0], p);
                self.chart_controls(&mut cells[1], p);
            });
        } else {
            self.interface_controls(ui, p);
            self.chart_controls(ui, p);
        }
        self.preference_controls(ui, p);
    }
    fn interface_controls(&mut self, ui: &mut Ui, p: Palette) {
        heading(ui, "Interface", p);
        row(
            ui,
            p,
            "Dark theme",
            "Use charcoal surfaces throughout the dashboard.",
            |ui| {
                toggle(ui, p, &mut self.theme.dark, "Dark theme", true);
            },
        );
        row(
            ui,
            p,
            "Accent colour",
            "Highlights, switches and the CPU series.",
            |ui| {
                ui.color_edit_button_srgb(&mut self.theme.accent);
            },
        );
        ui.horizontal_wrapped(|ui| {
            for (name, c) in [
                ("Blue", [73, 106, 255]),
                ("Deep blue", [1, 43, 237]),
                ("Mint", [45, 190, 145]),
                ("Violet", [150, 100, 240]),
                ("Rose", [225, 95, 130]),
            ] {
                if choice(ui, p, name, self.theme.accent == c)
                    .on_hover_text(format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]))
                    .clicked()
                {
                    self.theme.accent = c;
                }
            }
        });
        row(
            ui,
            p,
            "Interface scale",
            "Resize labels and controls together.",
            |ui| {
                slider(ui, p, egui::Slider::new(&mut self.theme.scale, 0.8..=1.5));
            },
        );
        row(
            ui,
            p,
            "Spacing",
            "Change the space between controls.",
            |ui| {
                slider(
                    ui,
                    p,
                    egui::Slider::new(&mut self.theme.spacing, 4.0..=20.0),
                );
            },
        );
        row(
            ui,
            p,
            "Corner radius",
            "Adjust the rounding of cards and controls.",
            |ui| {
                slider(ui, p, egui::Slider::new(&mut self.theme.rounding, 0..=20));
            },
        );
        row(
            ui,
            p,
            "Compact layout",
            "Shorter cards and up to four graphs in a row.",
            |ui| {
                toggle(ui, p, &mut self.theme.compact, "Compact layout", true);
            },
        );
    }
    fn chart_controls(&mut self, ui: &mut Ui, p: Palette) {
        heading(ui, "Dashboard", p);
        card(p).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let count = self.theme.visible.iter().filter(|v| **v).count();
            ui.horizontal_wrapped(|ui| {
                ui.label(title(
                    format!("Metric cards   {count} of 8 visible"),
                    12.5,
                    p.ink,
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add_enabled(count < 8, Button::new("Show all")).clicked() {
                        self.theme.visible.fill(true);
                    }
                });
            });
            ui.label(small("Choose which readings appear on Overview.", p));
            let n = if ui.available_width() >= 710. {
                4
            } else if ui.available_width() >= 320. {
                2
            } else {
                1
            };
            for first in (0..8).step_by(n) {
                ui.columns(n, |cols| {
                    for (offset, col) in cols.iter_mut().enumerate() {
                        let i = first + offset;
                        metric_button(col, p, METRICS[i], &mut self.theme.visible[i]);
                    }
                });
            }
        });
        row(
            ui,
            p,
            "Memory used in GiB",
            "Show RAM and VRAM as amounts on cards and graphs. Turn off for percentages.",
            |ui| {
                toggle(
                    ui,
                    p,
                    &mut self.theme.memory_used,
                    "Memory used in GiB",
                    true,
                );
            },
        );
        row(
            ui,
            p,
            "Second series colour",
            "GPU on most charts; VRAM on Memory.",
            |ui| {
                ui.color_edit_button_srgb(&mut self.theme.gpu_colour);
            },
        );
        row(ui, p, "Graph height", "Resize an expanded graph.", |ui| {
            slider(
                ui,
                p,
                egui::Slider::new(&mut self.theme.graph_height, 100.0..=320.0),
            );
        });
        row(
            ui,
            p,
            "History samples",
            "How many readings to keep in memory.",
            |ui| {
                slider(
                    ui,
                    p,
                    egui::Slider::new(&mut self.theme.history_samples, 30..=300),
                );
            },
        );
        heading(ui, "Live preview", p);
        if self.graph_card(ui, p, self.theme.graph.min(3), true) {
            self.theme.graph = self.theme.graph.min(3);
            let mut saved = super::load();
            saved.graph = self.theme.graph;
            match super::save(&saved) {
                Ok(()) => self.saved.graph = self.theme.graph,
                Err(e) => self.report(Err(e)),
            }
            self.page = 0;
        }
    }
    fn preference_controls(&mut self, ui: &mut Ui, p: Palette) {
        heading(ui, "Preferences", p);
        row(
            ui,
            p,
            "Save changes",
            "Keep the current appearance and monitoring settings for your next launch.",
            |ui| {
                if primary(ui, p, "Save preferences", true).clicked() {
                    self.save_preferences("Preferences saved");
                }
            },
        );
        row(
            ui,
            p,
            "Restore defaults",
            "Reset appearance and monitoring preferences, including alert thresholds.",
            |ui| {
                if ui.button("Reset defaults").clicked() {
                    self.replacement = Some(Theme::default());
                }
            },
        );
        card(p).show(ui,|ui|{
                ui.set_min_width(ui.available_width());
                ui.collapsing("Advanced: transfer preferences",|ui|{
                ui.label(small("Export your settings to the box below or paste a saved copy. Import asks for confirmation before replacing settings.",p));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Export theme JSON").clicked() {
                        self.theme.cpu_limit = self.cpu_limit;
                        self.theme.gpu_limit = self.gpu_limit;
                        match serde_json::to_string_pretty(&self.snapshot()) {
                            Ok(json) => {
                                self.json = json;
                                self.report(Ok("Theme exported to the text box".into()));
                            }
                            Err(e) => self.report(Err(format!("Export failed: {e}"))),
                        }
                    }
                    if ui.button("Import theme JSON").clicked() {
                        match serde_json::from_str::<Theme>(&self.json) {
                            Ok(t) => {
                                self.replacement=Some(t.clean());
                            }
                            Err(e) => self.report(Err(format!("Invalid theme JSON: {e}"))),
                        }
                    }
                });
                ui.add(
                    egui::TextEdit::multiline(&mut self.json)
                        .desired_width(f32::INFINITY).desired_rows(4)
                        .hint_text("Paste or copy theme JSON"),
                );
                });
            });
        if let Some(t) = self.replacement.clone() {
            let modal=egui::Modal::new("confirm-preferences".into()).show(ui.ctx(),|ui|{
                ui.set_width((ui.ctx().screen_rect().width()-60.).clamp(190.,375.));
                ui.label(title("Replace saved preferences?",16.,p.ink));
                ui.label("This replaces appearance, monitoring and alert settings, including any unsaved edits.");
                let flag=|v|if v{"On"}else{"Off"};
                ui.label(format!("Send to VR   {}\nTemperature alerts   {}\nBattery monitoring   {}",flag(t.live_transport),flag(t.temperature_alerts),flag(t.battery.enabled)));
                if t.live_transport{ui.label("Live alerts can be sent to Refract immediately.");}
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Cancel").clicked(){self.replacement=None;}
                    if primary(ui,p,"Apply and save",self.pending.is_none()).clicked(){let r=self.apply_replacement(t);self.report(r);self.replacement=None;}
                });
            });
            if modal.should_close() {
                self.replacement = None;
            }
        }
        feedback(ui, p, &self.status);
    }

    fn notification_page(&mut self, ui: &mut Ui, p: Palette) {
        if self.guide.index().is_none(){
            ui.horizontal_wrapped(|ui|{
                if choice(ui,p,"Compose & alerts",!self.journal.open).clicked(){self.journal.open=false;}
                if choice(ui,p,"Notification history",self.journal.open).clicked(){self.journal.open=true;}
            });
            if self.journal.open {card(p).show(ui,|ui|{ui.set_min_width(ui.available_width());self.journal.show(ui);});return;}
        }
        // Each guided step shows only the controls it describes.
        match self.guide.index() {
            Some(3) => {
                self.temp_controls(ui, p);
                return;
            }
            Some(4) => {
                self.battery_controls(ui, p);
                return;
            }
            _ => {}
        }
        heading(ui, "Transport", p);
        row(
            ui,
            p,
            "Live transport",
            "Off keeps messages on this PC. Turn on to send to Refract while it is running. This switch saves automatically.",
            |ui| {
                if toggle(
                    ui,
                    p,
                    &mut self.live,
                    "Live transport",
                    self.pending.is_none(),
                )
                .changed()
                {
                    self.reset_target();
                }
            },
        );
        heading(ui, "Notification", p);
        card(p).show(ui,|ui| {
            ui.set_min_width(ui.available_width());
            let previous=(self.level,self.duration);
            ui.label(title("Title",12.5,p.ink));let title_changed=ui.add(egui::TextEdit::singleline(&mut self.title).desired_width(f32::INFINITY)).changed();
            ui.label(title("Message",12.5,p.ink));let body_changed=ui.add(egui::TextEdit::multiline(&mut self.body).desired_rows(3).desired_width(f32::INFINITY)).changed();
            ui.horizontal_wrapped(|ui|{for (i,l) in ["Info","Success","Warning","Error"].iter().enumerate(){
                if choice(ui,p,l,self.level==i).clicked(){self.level=i;}
            }});
            slider(ui,p,egui::Slider::new(&mut self.duration,0.5..=300.).text("Duration (s)"));
            if title_changed || body_changed || previous!=(self.level,self.duration) {self.overlay.draft();}
            let mut action=None;
            ui.horizontal_wrapped(|ui| {
                if primary(ui,p,"Preview in VR scene",true).on_hover_text("Desktop simulation only. Nothing is sent.").clicked(){
                    self.overlay.play(0); self.overlay.expanded=true;
                }
                if primary(ui,p,if self.live {"Send"} else {"Simulate"},self.pending.is_none()).clicked(){action=Some(false);}
                if ui.add_enabled(self.pending.is_none()&&self.last_id.is_some(),Button::new("Update last")).clicked(){action=Some(true);}
            });
            if let Some(update)=action {
                match notifications::payload(&self.title,&self.body,LEVELS[self.level],self.duration,if update{self.last_id.as_deref()}else{None}) {
                    Ok(p)=>{if !self.live {self.overlay.play(0);} self.dispatch(p,true)},Err(e)=>{self.note=e;self.toast(self.note.clone(),true);},
                }
            }
            feedback(ui,p,&self.note);
            ui.label(small("Update last is available during the last manual notification’s lifetime. An ACK cannot confirm VR display.",p));
        });
        egui::CollapsingHeader::new("Guided headset test")
            .show(ui, |ui| self.headset_test_controls(ui, p));
        card(p).show(ui, |ui| self.overlay_panel(ui, p));
        if self.guide.index() == Some(2) {
            return;
        }
        if ui.available_width() >= 820. {
            ui.columns(2, |cells| {
                self.temp_controls(&mut cells[0], p);
                self.battery_controls(&mut cells[1], p);
            });
        } else {
            self.temp_controls(ui, p);
            self.battery_controls(ui, p);
        }
        if primary(ui, p, "Save alert preferences", true).clicked() {
            self.theme.cpu_limit = self.cpu_limit;
            self.theme.gpu_limit = self.gpu_limit;
            self.save_preferences("Alert preferences saved");
            self.note = self.status.clone();
        }
    }

    fn headset_test_controls(&mut self, ui: &mut Ui, p: Palette) {
        match &mut self.headset_test {
            HeadsetTest::Ready => {
                ui.label("Send one labelled notification through Refract and check your headset.");
                if !self.live {
                    ui.label("Turn on Live transport above or click Local dashboard in the top-right corner.");
                } else if self.pending.is_some() {
                    ui.label("Wait for the current notification to finish sending.");
                }
                if primary(ui, p, "Send test", self.live && self.pending.is_none()).clicked() {
                    self.send_headset_test(|payload| {
                        let (tx, rx) = std::sync::mpsc::channel();
                        std::thread::spawn(move || {
                            let _ = tx.send(notifications::send(payload, true).map(|id| (id, None)));
                        });
                        rx
                    });
                }
            }
            HeadsetTest::Sending => {
                ui.label("Sending the test to Refract…");
            }
            HeadsetTest::Finished { transport, seen } => {
                match transport {
                    Ok(()) => ui.label("Refract acknowledged the test. Check the headset for the overlay."),
                    Err(error) => ui.label(format!("Delivery could not be confirmed. {error}")),
                };
                ui.label("Did you see it in your headset?");
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(*seen == Some(true), "Yes, I saw it").clicked() {
                        *seen = Some(true);
                    }
                    if ui.selectable_label(*seen == Some(false), "No, I didn't see it").clicked() {
                        *seen = Some(false);
                    }
                });
                match seen {
                    Some(true) => { ui.label("Headset display confirmed by you."); }
                    Some(false) => {
                        ui.label("• Make sure SteamVR and Refract are running.");
                        ui.label("• Check that Live transport is on.");
                        ui.label("• If both overlays are running, try with XSOverlay closed.");
                    }
                    None => {}
                }
                if ui.button("Run another test").clicked() {
                    self.headset_test = HeadsetTest::Ready;
                }
            }
        }
    }

    fn temp_controls(&mut self, ui: &mut Ui, p: Palette) {
        heading(ui, "Temperature alerts", p);
        if self.sample.cpu_temp.is_none() {
            ui.label(small("No CPU temperature yet. Open Overview and choose CPU sensor setup. Available GPU alerts still work.",p));
        }
        row(
            ui,
            p,
            "Enable alerts",
            "Saved automatically. Enable Live transport for VR delivery.",
            |ui| {
                toggle(ui, p, &mut self.alerts, "Enable alerts", true);
            },
        );
        row(
            ui,
            p,
            "CPU threshold",
            "Alert at or above this temperature.",
            |ui| {
                slider(
                    ui,
                    p,
                    egui::Slider::new(&mut self.cpu_limit, 40.0..=110.).suffix(" °C"),
                );
            },
        );
        row(
            ui,
            p,
            "GPU threshold",
            "Alert at or above this temperature.",
            |ui| {
                slider(
                    ui,
                    p,
                    egui::Slider::new(&mut self.gpu_limit, 40.0..=110.).suffix(" °C"),
                );
            },
        );
        row(
            ui,
            p,
            "Alert cooldown",
            "Each sensor waits this long before repeating its own warning.",
            |ui| {
                slider(
                    ui,
                    p,
                    egui::Slider::new(&mut self.theme.cooldown_secs, 15..=3600).suffix(" s"),
                );
            },
        );
        heading(ui, "Live temperature", p);
        self.graph_card(ui, p, 0, false);
    }
    fn battery_presets(&mut self, ui: &mut Ui, p: Palette) {
        use super::battery::{Preset, Thresholds};

        let id = ui.id().with("battery-preset-preview");
        let mut selection = ui.data(|d| d.get_temp::<(Preset, bool)>(id));
        ui.label("Battery alert presets");
        ui.horizontal_wrapped(|ui| {
            for preset in Preset::ALL {
                if ui.button(preset.label()).clicked() {
                    selection = Some((preset, false));
                }
            }
        });
        if let Some((preset, replace)) = &mut selection {
            ui.label(format!("Preview: {}", preset.label()));
            ui.checkbox(
                replace,
                "Reset included thresholds to 20% low and 10% critical",
            );
            let current = &self.theme.battery;
            let next = preset.preview(current, *replace);
            let state = |on| if on { "On" } else { "Off" };
            let thresholds = |value: Thresholds| {
                let critical = value.active_critical();
                let mut text = format!("{}% low, {}% critical", value.low, critical);
                if critical != value.critical {
                    text.push_str(&format!(" ({}% preferred)", value.critical));
                }
                text
            };
            ui.label(format!(
                "Monitor batteries: {} → On",
                state(current.enabled)
            ));
            for (idx, (group, before, after)) in [
                ("Headset", current.headset, next.headset),
                ("Controllers", current.controllers, next.controllers),
                ("Trackers", current.trackers, next.trackers),
            ]
            .into_iter()
            .enumerate()
            {
                ui.label(format!(
                    "{group}: {} → {}",
                    state(!current.excluded[idx]),
                    state(!next.excluded[idx]),
                ));
                let before_text = thresholds(before);
                ui.label(if before == after {
                    format!("{before_text} (kept)")
                } else {
                    format!("{before_text} → {}", thresholds(after))
                });
            }
            ui.label(small("Only supported devices with readings can send warnings. Live transport is unchanged.", p));
            ui.horizontal(|ui| {
                if primary(ui, p, "Apply preset", true).clicked() {
                    let result = self.apply_battery_preset(next);
                    if result.is_ok() {
                        selection = None;
                    }
                    self.report(result);
                }
                if ui.button("Cancel preset").clicked() {
                    selection = None;
                }
            });
        }
        ui.data_mut(|d| {
            if let Some(selection) = selection {
                d.insert_temp(id, selection);
            } else {
                d.remove::<(Preset, bool)>(id);
            }
        });
    }

    fn apply_battery_preset(&mut self, next: super::battery::Config) -> Result<String, String> {
        let mut stored = super::load();
        stored.battery = next.clone();
        super::save(&stored)?;
        self.saved.battery = next.clone();
        self.theme.battery = next;
        Ok("Battery preset applied and saved".into())
    }

    fn battery_controls(&mut self, ui: &mut Ui, p: Palette) {
        heading(ui, "VR batteries - OpenVR", p);
        self.battery_presets(ui, p);
        if self.theme.battery.enabled && !self.live {
            ui.label(small(
                "Monitoring locally. Turn on Live transport to receive battery warnings in VR.",
                p,
            ));
        }
        row(
            ui,
            p,
            "Monitor batteries",
            "Headset, controllers and trackers. Enable live transport for VR warnings.",
            |ui| {
                toggle(
                    ui,
                    p,
                    &mut self.theme.battery.enabled,
                    "Monitor batteries",
                    true,
                );
            },
        );
        let battery = &mut self.theme.battery;
        if battery.enabled {
            feedback(ui, p, &self.monitor.status);
        }
        for (idx, (group, c)) in [
            ("Headset", &mut battery.headset),
            ("Controllers", &mut battery.controllers),
            ("Trackers", &mut battery.trackers),
        ]
        .into_iter()
        .enumerate()
        {
            ui.push_id(group, |ui| {
                let mut on = !battery.excluded[idx];
                row(
                    ui,
                    p,
                    group,
                    if on {
                        "Include in status and warnings."
                    } else {
                        "Off. Your thresholds are kept."
                    },
                    |ui| {
                        toggle(ui, p, &mut on, group, true);
                    },
                );
                battery.excluded[idx] = !on;
                if !on {
                    return;
                }
                row(
                    ui,
                    p,
                    "Low battery",
                    "Warn at or below this charge.",
                    |ui| slider(ui, p, egui::Slider::new(&mut c.low, 2..=100).suffix("%")),
                );
                c.clean();
                let shown = c.active_critical();
                let detail = if shown < c.critical {
                    format!("Limited by Low. Restores to {}% when possible.", c.critical)
                } else {
                    "Must stay below Low battery.".to_owned()
                };
                row(ui, p, "Critical battery", &detail, |ui| {
                    slider(
                        ui,
                        p,
                        egui::Slider::from_get_set(1.0..=99.0, |input| {
                            if let Some(value) = input {
                                c.edit_critical(value.round() as u8);
                            }
                            f64::from(c.active_critical())
                        })
                        .integer()
                        .suffix("%"),
                    );
                });
            });
        }
    }
    fn snapshot(&self) -> Theme {
        let mut t = self.theme.clone();
        t.live_transport = self.live;
        t.temperature_alerts = self.alerts;
        t.cpu_limit = self.cpu_limit;
        t.gpu_limit = self.gpu_limit;
        t
    }
    fn apply_replacement(&mut self, t: Theme) -> Result<String, String> {
        if self.pending.is_some() {
            return Err("Wait until the message finishes sending.".into());
        }
        let t = t.clean();
        super::save(&t)?;
        self.reset_target();
        self.note.clear();
        self.last_alert = [None; 2];
        self.live = t.live_transport;
        self.alerts = t.temperature_alerts;
        self.cpu_limit = t.cpu_limit;
        self.gpu_limit = t.gpu_limit;
        self.saved = t.clone();
        self.theme = t;
        Ok("Preferences applied and saved".into())
    }
    fn store_tray_preference(&mut self) {
        let mut t = super::load();
        t.minimise_to_tray = self.theme.minimise_to_tray;
        match super::save(&t) {
            Ok(()) => {
                self.saved.minimise_to_tray = t.minimise_to_tray;
                self.report(Ok("Desktop preference saved".into()));
            }
            Err(e) => self.report(Err(format!("Could not save tray preference: {e}"))),
        }
    }
    fn save_preferences(&mut self, message: &str) {
        self.theme.live_transport = self.live;
        self.theme.temperature_alerts = self.alerts;
        self.theme.cpu_limit = self.cpu_limit;
        self.theme.gpu_limit = self.gpu_limit;
        self.toasts
            .retain(|(s, _, _, _)| !s.starts_with("Preferences changed"));
        let result = super::save(&self.theme);
        if result.is_ok() {
            self.saved = self.theme.clone();
        }
        self.report(
            result
                .map(|_| message.into())
                .map_err(|e| format!("Could not save preferences: {e}")),
        );
    }
    fn desktop_page(&mut self, ui: &mut Ui, p: Palette, ctx: &Context) {
        heading(ui, "Background activity", p);
        info_tiles(
            ui,
            p,
            &[
                (
                    "System tray",
                    if self.desktop.tray_ready() {
                        "Ready"
                    } else {
                        "Unavailable"
                    },
                    if self.desktop.tray_ready() {
                        "Double-click the tray icon to return."
                    } else {
                        "Use normal minimise until the tray is available."
                    },
                ),
                (
                    "Live transport",
                    if self.live { "Enabled" } else { "Local only" },
                    "Change VR delivery in Notifications.",
                ),
                (
                    "Battery monitor",
                    if self.theme.battery.enabled {
                        "Enabled"
                    } else {
                        "Off"
                    },
                    "SteamVR reports charge every 15 seconds.",
                ),
            ],
        );
        heading(ui, "Window behaviour", p);
        row(
            ui,
            p,
            "Minimise to system tray",
            "Keep sampling after the window is hidden.",
            |ui| {
                if toggle(
                    ui,
                    p,
                    &mut self.theme.minimise_to_tray,
                    "Minimise to system tray",
                    self.desktop.tray_ready(),
                )
                .changed()
                {
                    self.store_tray_preference();
                }
            },
        );
        if let Some(r) = self.desktop.ui(ui, ctx, p) {
            self.report(r.map_err(|e| format!("Startup change failed: {e}")));
        }
        #[cfg(windows)]
        {
            heading(ui, "Startup and shutdown", p);
            let status = self.vr_startup.status().to_owned();
            row(ui, p, "Start with SteamVR", &status, |ui| {
                let enabled = self.vr_startup.enabled();
                if primary(ui, p, if enabled { "Disable" } else { "Enable" }, true).clicked() {
                    self.vr_startup.request(!enabled);
                    ctx.request_repaint();
                }
                if ui.button("Refresh").clicked() {
                    self.vr_startup.refresh();
                    ctx.request_repaint();
                }
            });
            self.vr_startup.inspect_if_due(ctx);
            let mut start_hidden = self.theme.start_in_tray;
            let mut steamvr_only = self.theme.start_in_tray_only_with_steamvr;
            let tray_ready = self.desktop.tray_ready();
            row(ui, p, "Start in system tray",
                "Start with the window hidden. Use the tray icon to restore it.", |ui| {
                toggle(ui, p, &mut start_hidden, "Start Companion in the system tray", tray_ready);
            });
            ui.indent("tray-launch-scope", |ui| {
                row(ui, p, "Only when SteamVR launches Companion",
                    "Opening Companion yourself, starting with Windows, or restarting after an update shows the window.", |ui| {
                    toggle(ui, p, &mut steamvr_only, "Only start in the tray when SteamVR launches Companion", tray_ready && start_hidden);
                });
            });
            if (start_hidden, steamvr_only) != (self.theme.start_in_tray, self.theme.start_in_tray_only_with_steamvr) {
                let mut stored = self.saved.clone();
                stored.start_in_tray = start_hidden;
                stored.start_in_tray_only_with_steamvr = steamvr_only;
                match super::save(&stored) {
                    Ok(()) => {
                        self.theme.start_in_tray = start_hidden;
                        self.theme.start_in_tray_only_with_steamvr = steamvr_only;
                        self.saved = stored;
                    }
                    Err(e) => self.toast(format!("Could not save startup preference: {e}"), true),
                }
            }
            self.steamvr_settings(ui, p, ctx);
        }
    }

    #[cfg(windows)]
    fn steamvr_settings(&mut self, ui: &mut Ui, p: Palette, ctx: &Context) {
        heading(ui, "SteamVR dashboard", p);
        let mut enabled = self.theme.steamvr_dashboard;
        let mut show_intro = !self.theme.steamvr_reduce_motion;
        let mut size = self.theme.steamvr_size.min(2);
        row(ui, p, "Companion tab",
            "Open the same Companion controls inside SteamVR.", |ui| {
            toggle(ui, p, &mut enabled, "Enable Companion's SteamVR dashboard", true);
        });
        card(p).inner_margin(Margin::symmetric(12, 9)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(title("VR panel size", 12.5, p.ink));
            ui.label(small("Change the SteamVR panel only. Your Windows window stays the same.", p));
            ui.add_space(3.);
            ui.horizontal_wrapped(|ui| {
                for (index, label) in ["Compact", "Comfortable", "Large"].into_iter().enumerate() {
                    let chosen = size == index as u8;
                    let r = ui.add_enabled(enabled, Button::new(title(label, 12.0,
                        if chosen { p.active_ink } else { p.ink }))
                        .selected(chosen)
                        .fill(if chosen { p.selected } else { p.rail })
                        .stroke(Stroke::new(1_f32, if chosen { p.accent } else { p.border }))
                        .corner_radius(p.radius.min(7))
                        .min_size(vec2(70., 32.)));
                    if r.clicked() { size = index as u8; }
                }
            });
        });
        row(ui, p, "Play startup intro",
            "Show the animated Companion logo and welcome message in your view.", |ui| {
            toggle(ui, p, &mut show_intro, "Play the SteamVR startup intro", enabled);
        });
        row(ui, p, "Preview the intro",
            "Close the SteamVR dashboard after choosing Replay to see it.", |ui| {
            if primary(ui, p, "Replay VR logo", enabled).clicked() {
                self.steamvr_replay = true;
                self.toast("Intro queued. Close the SteamVR dashboard to watch.", false);
                ctx.request_repaint();
            }
        });
        if enabled != self.theme.steamvr_dashboard
            || !show_intro != self.theme.steamvr_reduce_motion
            || size != self.theme.steamvr_size {
            let mut stored = self.saved.clone();
            stored.steamvr_dashboard = enabled;
            stored.steamvr_reduce_motion = !show_intro;
            stored.steamvr_size = size;
            match super::save(&stored) {
                Ok(()) => {
                    self.saved = stored;
                    self.theme.steamvr_dashboard = enabled;
                    self.theme.steamvr_reduce_motion = !show_intro;
                    self.theme.steamvr_size = size;
                }
                Err(e) => self.toast(format!("Could not save dashboard preferences: {e}"), true),
            }
        }
    }

    fn about(&mut self, ui: &mut Ui, p: Palette) {
        if self.guide.index() == Some(7) {
            heading(ui, "Your setup", p);
            info_tiles(
                ui,
                p,
                &[
                    (
                        "VR messages",
                        if self.live { "On" } else { "Off" },
                        if self.live {
                            "Keep Refract open for delivery."
                        } else {
                            "Previews stay on this PC."
                        },
                    ),
                    (
                        "Temperature alerts",
                        if self.alerts { "On" } else { "Off" },
                        if self.alerts && self.live {
                            "Warnings go to Refract."
                        } else if self.alerts {
                            "Warnings appear on this dashboard."
                        } else {
                            "Sensor readings still work."
                        },
                    ),
                    (
                        "VR batteries",
                        if self.theme.battery.enabled {
                            "On"
                        } else {
                            "Off"
                        },
                        if self.theme.battery.enabled {
                            "Requires SteamVR and supported devices."
                        } else {
                            "No background battery checks."
                        },
                    ),
                ],
            );
            if self.theme.battery.enabled && !self.live {
                ui.label(small("Battery levels appear under Notifications. Turn on Live transport in Notifications for headset warnings.",p));
            }
            ui.label(small(
                "You can change any of these choices later. Save & finish returns to Overview.",
                p,
            ));
            return;
        }
        if self.guide.index().is_none() && !self.bench.running() {
            row(
                ui,
                p,
                "Guided setup",
                "Revisit all eight steps with your current settings.",
                |ui| {
                    if primary(ui, p, "Replay welcome tour", true).clicked() {
                        self.begin_tour();
                    }
                },
            );
        }
        heading(ui, "Updates", p);
        let safe = self.snapshot() == self.saved && !self.bench.running() && self.pending.is_none();
        if !cfg!(feature="dashboard-preview") {card(p).show(ui, |ui| self.updates.ui(ui, safe));}
        heading(ui, "Community", p);
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to(
                "Browse source code",
                "https://github.com/xBarbarionX/Refract-Companion",
            );
            ui.hyperlink_to(
                "Report a bug or suggest a feature",
                "https://github.com/xBarbarionX/Refract-Companion/issues/new/choose",
            );
            ui.hyperlink_to(
                "Contribute",
                "https://github.com/xBarbarionX/Refract-Companion/blob/main/CONTRIBUTING.md",
            );
        });
        heading(ui, "Companion", p);
        info_tiles(
            ui,
            p,
            &[
                ("Release", env!("CARGO_PKG_VERSION"), "Windows x64 portable"),
                (
                    "Interface",
                    if self.theme.dark { "Dark" } else { "Light" },
                    if self.theme.compact {
                        "Compact layout"
                    } else {
                        "Standard layout"
                    },
                ),
                (
                    "Sensor history",
                    &format!("{} samples", self.history.len()),
                    "Current session only",
                ),
            ],
        );
        card(p).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(title(
                format!("Refract Companion {}", env!("CARGO_PKG_VERSION")),
                14.,
                p.ink,
            ));
            ui.label(small(
                "Independent Rust desktop companion. Not an official Refract release.",
                p,
            ));
            ui.label(small(
                "Embedded Noto Sans typography; original desktop interface glyphs.",
                p,
            ));
        });
        ui.hyperlink_to(
            "LibreHardwareMonitor 0.9.6 source (MPL 2.0)",
            "https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/tree/v0.9.6",
        );
        ui.collapsing("CPU reader licences", |ui| {
            ui.label(small(include_str!("libre/NOTICES.txt"), p));
        });
        heading(ui, "Local data", p);
        card(p).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(title("Settings file", 12.5, p.ink));
            ui.label(small(super::path().display().to_string(), p));
            if primary(ui, p, "Open local data folder", true)
                .on_hover_text("Settings, window position, sensor exports and benchmark reports")
                .clicked()
            {
                let result = super::path()
                    .parent()
                    .ok_or_else(|| "Missing data folder".to_string())
                    .and_then(super::bench::open);
                self.report(
                    result
                        .map(|_| "Opened local data folder".to_owned())
                        .map_err(|e| format!("Could not open local data: {e}")),
                );
            }
            ui.separator();
            for (name, desc) in [
                (
                    "theme.json",
                    "Appearance, monitoring preferences and thresholds",
                ),
                ("window.json", "Window size, position and maximised state"),
                ("exports", "Sensor history CSV files"),
                ("benchmarks", "Saved reports and benchmark samples"),
            ] {
                ui.horizontal_wrapped(|ui| {
                    ui.add_sized(
                        [114., 18.],
                        egui::Label::new(title(name, 12., p.active_ink)),
                    );
                    ui.label(small(desc, p));
                });
            }
            ui.label(small(
                "Live transport is opt-in. No internet connection is needed for monitoring.",
                p,
            ));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accent_text_chooses_black_and_white_appropriately() {
        let mut t = Theme {
            accent: [255, 255, 255],
            ..Default::default()
        };
        assert_eq!(Palette::new(&t).ink_on_accent(), Color32::BLACK);
        t.accent = [0, 0, 0];
        assert_eq!(Palette::new(&t).ink_on_accent(), Color32::WHITE);
    }
    #[test]
    fn feedback_stays_local_and_coalesces() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.live = true;
        app.report(Ok("Saved".into()));
        app.report(Ok("Saved".into()));
        app.report(Err("Disk full".into()));
        assert_eq!(app.toasts.len(), 2);
        assert!(app.toasts.back().unwrap().1);
        assert!(app.pending.is_none());
        let _ = ctx.run(Default::default(), |ctx| app.draw_surface(ctx, false));
    }
    #[test]
    fn manual_target_survives_automatic_ack_then_expires() {
        let mut app = App::new(&Context::default());
        app.theme.battery.enabled = false;
        app.last_id = Some("original".into());
        let (tx, rx) = std::sync::mpsc::channel();
        let now = std::time::Instant::now();
        app.pending = Some(super::super::Pending {
            rx,
            manual: false,
            deadline: now,
        });
        tx.send(Ok(("alert".into(), None))).unwrap();
        app.service();
        assert_eq!(app.last_id.as_deref(), Some("original"));
        app.expires = Some(now);
        app.service();
        assert!(app.last_id.is_none());
    }
    #[test]
    fn metric_click_keeps_geometry() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        for dark in [true, false] {
            app.theme.dark = dark;
            let p = Palette::new(&app.theme);
            for label in METRICS {
                let mut selected = false;
                let mut draw = |events| {
                    let mut rect = Rect::NOTHING;
                    let _ = ctx.run(
                        egui::RawInput {
                            events,
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                ui.set_width(156.);
                                rect = metric_button(ui, p, label, &mut selected).rect;
                            });
                        },
                    );
                    (rect, selected)
                };
                let (r, _) = draw(vec![]);
                let pos = r.center();
                for expected in [true, false] {
                    for pressed in [true, false] {
                        let (after, on) = draw(vec![
                            egui::Event::PointerMoved(pos),
                            egui::Event::PointerButton {
                                pos,
                                button: egui::PointerButton::Primary,
                                pressed,
                                modifiers: Default::default(),
                            },
                        ]);
                        assert_eq!(after, r);
                        if !pressed {
                            assert_eq!(on, expected);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn draws_each_page_in_both_modes_and_at_high_zoom() {
        let ctx = Context::default();
        for width in [520., 760., 1120., 1600.] {
            let input = || egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 820.))),
                ..Default::default()
            };
            let mut app = App::new(&ctx);
            for dark in [true, false] {
                app.theme.dark = dark;
                app.theme.scale = if dark { 1.0 } else { 1.5 };
                for (page, name) in PAGES.iter().enumerate() {
                    app.page = page;
                    let output = ctx.run(input(), |ctx| app.draw_surface(ctx, false));
                    assert!(!output.shapes.is_empty(), "{} was blank", name);
                }
            }
        }
    }
}
fn result_card(ui: &mut Ui, p: Palette, r: &crate::bench::Report) {
    card(p).inner_margin(Margin::same(12)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(title(r.title(), 14., p.ink));
        ui.label(small(
            format!(
                "{}  |  {} logical processors",
                r.system, r.logical_processors
            ),
            p,
        ));
        for phase in &r.phases {
            let s = &phase.stats;
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(title(
                    format!(
                        "{:?}    {:.1} s    {} samples",
                        phase.mode, s.seconds, s.count
                    ),
                    13.,
                    p.ink,
                ));
                if let Some(pass) = s.hidden_pass {
                    let col = match (pass, ui.visuals().dark_mode) {
                        (true, true) => Color32::from_rgb(86, 225, 165),
                        (true, false) => Color32::from_rgb(0, 113, 70),
                        (false, true) => Color32::from_rgb(255, 157, 121),
                        _ => Color32::from_rgb(170, 48, 13),
                    };
                    ui.label(title(
                        if pass {
                            "PASS   < 1% CPU"
                        } else {
                            "MISSED   >= 1% CPU"
                        },
                        12.,
                        col,
                    ));
                }
            });
            if s.count > 0 {
                if phase.rows.len() > 1 {
                    let (r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 78.), Sense::hover());
                    let paint = ui.painter_at(r);
                    paint.rect_filled(r, 5, p.rail);
                    let max = s.peak[0].max(1.) * 1.15;
                    let plot = Rect::from_min_max(r.min + vec2(72., 8.), r.max - vec2(10., 8.));
                    let y = |v: f64| plot.bottom() - plot.height() * (v / max).clamp(0., 1.) as f32;
                    paint.text(
                        r.left_center() + vec2(8., 0.),
                        Align2::LEFT_CENTER,
                        "CPU %",
                        FontId::proportional(11.),
                        p.muted,
                    );
                    let pts = phase
                        .rows
                        .iter()
                        .map(|row| {
                            pos2(
                                plot.left()
                                    + plot.width() * (row.seconds / s.seconds.max(0.001)) as f32,
                                y(row.cpu_percent),
                            )
                        })
                        .collect();
                    paint.line_segment(
                        [
                            pos2(plot.left(), y(s.avg[0])),
                            pos2(plot.right(), y(s.avg[0])),
                        ],
                        Stroke::new(1_f32, p.border),
                    );
                    paint.add(Shape::line(pts, Stroke::new(1.7_f32, p.active_ink)));
                }
                egui::Grid::new(("metrics", format!("{:?}", phase.mode)))
                    .spacing([18., 4.])
                    .show(ui, |ui| {
                        for v in ["", "CPU", "Working set", "Private"] {
                            ui.label(small(v, p));
                        }
                        ui.end_row();
                        for (label, data) in [("Average", s.avg), ("Peak", s.peak)] {
                            ui.label(label);
                            ui.label(format!("{:.3}%", data[0]));
                            ui.label(format!("{:.2} MiB", data[1]));
                            ui.label(format!("{:.2} MiB", data[2]));
                            ui.end_row();
                        }
                    });
            }
        }
    });
}
impl App {
    fn diagnostics(&mut self, ui: &mut Ui, p: Palette) {
        use crate::bench::{open, root, Plan};
        let ctx = ui.ctx().clone();
        let b = &mut self.bench;
        b.load();
        let mut feedback = None;
        if let Some((label, fraction)) = b.progress() {
            heading(ui, &label, p);
            ui.add(
                egui::ProgressBar::new(fraction)
                    .fill(p.accent)
                    .show_percentage()
                    .animate(false),
            );
            ui.label(small("While hidden, restore from the tray to cancel.", p));
            if ui.button("Cancel Benchmark").clicked() {
                feedback = Some(b.finish(&ctx, &self.desktop, Err("Cancelled".into())));
            }
        } else {
            card(p).inner_margin(Margin::same(12)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label("Seconds per phase");
                    slider(
                        ui,
                        p,
                        egui::Slider::new(&mut b.seconds, 10..=600).suffix(" s"),
                    );
                    ui.label(small(
                        format!("Full run takes about {} s", 2 * b.seconds + 10),
                        p,
                    ));
                });
                let help = if self.desktop.tray_ready() {"Allow 5 seconds to settle before each phase. Restore from the tray to cancel."} else {"System tray unavailable. Run Visible Benchmark now or reopen Companion from your Windows desktop for the full test."};
                ui.label(small(help, p));
                ui.horizontal_wrapped(|ui| {
                    for (name, plan) in [
                        ("Run Full Benchmark", Plan::Full),
                        ("Run Visible Benchmark", Plan::Visible),
                        ("Run Hidden Benchmark", Plan::Hidden),
                    ] {
                        let enabled = plan.available(self.desktop.tray_ready());
                        let clicked = if plan == Plan::Full {
                            primary(ui, p, name, enabled)
                        } else {
                            ui.add_enabled(enabled,egui::Button::new(name))
                        };
                        if clicked.clicked() {
                            if let Err(e) = b.start(&ctx, &self.desktop, plan) {
                                feedback = Some(Err(e));
                            }
                        }
                    }
                });
            });
        }
        if b.running() {
            return;
        }
        if let Some(r) = &b.unsaved {
            ui.label("Unsaved result");
            result_card(ui, p, r);
            if ui.button("Copy Summary").clicked() {
                ctx.copy_text(r.summary());
            }
        }
        heading(ui, "Results & history", p);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!b.records.is_empty(), Button::new("View Latest Results"))
                .clicked()
            {
                b.selected = 0;
                b.compare = None;
                b.confirm = false;
            }
            if ui.button("Open Results Folder").clicked() {
                feedback = Some(open(&root()));
            }
        });
        if b.records.is_empty() {
            info_tiles(
                ui,
                p,
                &[
                    (
                        "Visible",
                        "Dashboard open",
                        "Measures the cost of drawing the dashboard.",
                    ),
                    (
                        "Hidden",
                        "Tray mode",
                        "Checks background CPU against the 1% target.",
                    ),
                    (
                        "Reports",
                        "Saved locally",
                        "Compare CPU, working set and private memory.",
                    ),
                ],
            );
            ui.label(small(
                "Run a benchmark to see local reports here. Hidden CPU target: below 1%.",
                p,
            ));
        } else {
            let prev = b.selected;
            egui::ComboBox::from_id_salt("run")
                .width(ui.available_width().min(490.))
                .selected_text(b.records[b.selected].1.title())
                .show_ui(ui, |ui| {
                    for (i, (_, r)) in b.records.iter().enumerate() {
                        ui.selectable_value(&mut b.selected, i, r.title());
                    }
                });
            if prev != b.selected {
                b.confirm = false;
                b.compare = None;
            }
            let r = &b.records[b.selected].1;
            ui.push_id("current", |ui| result_card(ui, p, r));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copy Summary").clicked() {
                    ctx.copy_text(b.records[b.selected].1.summary());
                    feedback = Some(Ok("Summary copied".into()));
                }
                if ui.button("Export Results").clicked() {
                    feedback = Some(b.export());
                }
                if ui.button("Delete run").clicked() {
                    b.confirm = true;
                }
            });
            if b.records.len() > 1 {
                egui::ComboBox::from_id_salt("compare")
                    .width(ui.available_width().min(490.))
                    .selected_text(
                        b.compare
                            .map(|i| b.records[i].1.title())
                            .unwrap_or("Compare with another run".into()),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut b.compare, None, "No comparison");
                        for (i, (_, r)) in b.records.iter().enumerate() {
                            if i != b.selected {
                                ui.selectable_value(&mut b.compare, Some(i), r.title());
                            }
                        }
                    });
                if let Some(i) = b.compare {
                    ui.push_id("other", |ui| result_card(ui, p, &b.records[i].1));
                }
            }
            if b.confirm {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Permanently delete the selected run and its samples?");
                    if ui.button("Confirm deletion").clicked() {
                        feedback = Some(b.remove());
                    }
                    if ui.button("Keep run").clicked() {
                        b.confirm = false;
                    }
                });
            }
        }
        if let Some(r) = feedback {
            self.report(r);
        }
    }
}

#[test]
fn animated_menu_hover_click_and_collapse() {
    for dark in [true, false] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let palette = Palette::new(&Theme {
            dark,
            ..Default::default()
        });
        let mut time = 0.;
        let mut page = 0;
        let mut frame = |x: f32, y: f32, click: Option<bool>| {
            time += 0.025;
            let point = pos2(x, y);
            let mut events = vec![egui::Event::PointerMoved(point)];
            if let Some(pressed) = click {
                events.push(egui::Event::PointerButton {
                    pos: point,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                });
            }
            let mut width = 0.;
            let _ = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(760., 520.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    width = navigation(
                        ctx,
                        palette,
                        Rect::from_min_size(pos2(0., 30.), vec2(RAIL, 490.)),
                        &mut page,
                    );
                },
            );
            (width, page)
        };
        assert_eq!(frame(300., 55., None).0, 0.);
        for _ in 0..4 {
            frame(25., 55., None);
        }
        let mid = frame(25., 55., None).0;
        assert!(mid > 0. && mid < 1.);
        for _ in 0..12 {
            frame(25., 55., None);
        }
        assert_eq!(frame(104., 77., None).0, 1.);
        for (y, target) in [
            (97., 1),
            (137., 2),
            (177., 3),
            (217., 5),
            (492., 4),
            (57., 0),
        ] {
            frame(104., y, None);
            frame(104., y, Some(true));
            assert_eq!(frame(104., y, Some(false)), (1., target));
        }
        for _ in 0..4 {
            frame(310., 50., None);
        }
        let mid = frame(310., 50., None).0;
        assert!(mid > 0. && mid < 1.);
        for _ in 0..12 {
            frame(310., 50., None);
        }
        assert_eq!(frame(310., 50., None).0, 0.);
    }
}

#[test]
fn alert_preferences_survive_reopening() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    assert!(!app.live && !app.alerts);
    for (live, alerts) in [(true, true), (false, true), (true, false), (false, false)] {
        app.live = live;
        app.alerts = alerts;
        app.cpu_limit = 77.;
        app.gpu_limit = 81.;
        app.save_preferences("Saved");
        let next = App::new(&ctx);
        assert_eq!(
            (next.live, next.alerts, next.cpu_limit, next.gpu_limit),
            (live, alerts, 77., 81.)
        );
    }
    std::fs::remove_dir_all(super::path().parent().unwrap()).unwrap();
}

#[test]
fn page_motion_changes_only_on_navigation() {
    let mut motion = PageMotion::default();
    assert_eq!(motion.progress((0, None), 0.), 1.);
    assert_eq!(motion.progress((2, None), 1.), 0.);
    let mid = motion.progress((2, None), 1.12);
    assert!(mid > 0. && mid < 1.);
    assert_eq!(motion.progress((2, Some(2)), 1.13), 0.);
    assert_eq!(motion.progress((2, Some(3)), 1.15), 0.);
    assert_eq!(motion.progress((2, Some(2)), 1.19), 0.);
    assert_eq!(motion.progress((2, Some(2)), 1.5), 1.);
    assert!(motion.start.is_none());
    assert_eq!(motion.progress((2, Some(2)), 5.), 1.);
}

#[test]
fn graph_layout_and_sensor_pairs() {
    assert_eq!(graph_columns(880., false, 10.), 2);
    assert_eq!(graph_columns(880., true, 10.), 4);
    assert_eq!(graph_columns(600., true, 10.), 2);
    assert_eq!(graph_columns(360., false, 10.), 1);
    let s = super::hardware::Sample {
        cpu_temp: Some(1.),
        gpu_temp: Some(2.),
        cpu: Some(3.),
        gpu: Some(4.),
        cpu_power: Some(5.),
        native_cpu: [false; 2],
        libre_cpu: [false; 2],
        libre_status: "",
        elevated_reader: false,
        hw_check: [None, None],
        libre_detail: String::new(),
        gpu_power: Some(6.),
        ram: Some(7.),
        vram: None,
        used_gib: [Some(8.), None],
    };
    for (i, v) in [
        [Some(1.), Some(2.)],
        [Some(3.), Some(4.)],
        [Some(5.), Some(6.)],
        [Some(7.), None],
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(graph_values(i, &s), v);
    }
}

#[test]
fn overview_preview_clicks_and_history_isolation() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.theme.visible = [false; 8];
    app.history.push_back(Default::default());
    let dir = super::bench::root();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("sentinel"), "benchmark").unwrap();
    let frame = |a: &mut App, events: Vec<egui::Event>| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1050., 850.))),
                events,
                ..Default::default()
            },
            |ctx| a.draw_surface(ctx, false),
        )
    };
    let click = |a: &mut App, label: &str, preview: bool| {
        frame(a, vec![]);
        let output = frame(a, vec![]);
        let pt = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() / 2.),
                _ => None,
            })
            .next_back()
            .unwrap_or_else(|| panic!("Missing {label}"));
        let pt = if preview { pt + vec2(5., 55.) } else { pt };
        frame(a, vec![egui::Event::PointerMoved(pt)]);
        for pressed in [true, false] {
            frame(
                a,
                vec![egui::Event::PointerButton {
                    pos: pt,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }],
            );
        }
    };
    for compact in [false, true] {
        app.theme.compact = compact;
        for (i, name) in GRAPH_NAMES.iter().enumerate() {
            click(&mut app, "All graphs", false);
            assert_eq!(app.theme.graph, ALL_GRAPHS);
            assert_eq!(super::load().graph, ALL_GRAPHS);
            click(&mut app, name, true);
            assert_eq!(app.theme.graph, i);
        }
    }
    click(&mut app, "Export sensor CSV", false);
    assert_eq!(
        std::fs::read_dir(super::path().with_file_name("exports"))
            .unwrap()
            .count(),
        1
    );
    click(&mut app, "Clear graph history", false);
    assert!(app.history.is_empty());
    assert_eq!(
        std::fs::read_to_string(dir.join("sentinel")).unwrap(),
        "benchmark"
    );
    std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
}

#[test]
fn tray_autosave_does_not_commit_other_edits() {
    let mut a = App::new(&Context::default());
    a.theme.compact = true;
    a.cpu_limit = 101.;
    a.theme.minimise_to_tray = true;
    a.store_tray_preference();
    let t = super::load();
    assert!(t.minimise_to_tray);
    assert!(!t.compact);
    assert_ne!(t.cpu_limit, 101.);
    assert!(a.saved != a.snapshot());
}
#[test]
fn confirmed_preferences_update_runtime_and_disk() {
    let mut a = App::new(&Context::default());
    let t = Theme {
        live_transport: true,
        temperature_alerts: true,
        cpu_limit: 86.,
        gpu_limit: 88.,
        ..Default::default()
    };
    a.apply_replacement(t).unwrap();
    assert!(a.live && a.alerts && a.snapshot() == super::load());
    a.last_id = Some("old".into());
    a.apply_replacement(Theme::default()).unwrap();
    assert!(!a.live && !a.alerts && a.last_id.is_none());
    assert!(a.saved == super::load() && a.snapshot() == Theme::default());
}

#[test]
fn toast_transition() {
    assert_eq!(toast_alpha(0., 4.), 0.);
    assert_eq!(toast_alpha(0.12, 3.), 0.5);
    assert_eq!(toast_alpha(1., 2.), 1.);
    assert_eq!(toast_alpha(3.84, 0.16), 0.5);
    assert_eq!(toast_alpha(4., 0.), 0.);
}

#[test]
fn battery_preset_preview_cancel_apply_and_reload() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    let mut original = Theme::default();
    original.battery.headset.low = 12;
    original.battery.headset.critical = 15;
    original.battery.controllers.low = 36;
    original.battery.trackers.low = 40;
    super::save(&original).unwrap();
    app.theme = original.clone();
    app.theme.compact = true;
    app.saved = original.clone();

    let frame = |app: &mut App, events| {
        let palette = Palette::new(&app.theme);
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(700., 500.))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.battery_presets(ui, palette));
            },
        )
    };
    let click = |app: &mut App, label: &str| {
        let output = frame(app, vec![]);
        let pos = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(text) if text.galley.text() == label => {
                    Some(text.pos + text.galley.size() / 2.)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing {label}"));
        frame(app, vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }],
            );
        }
    };

    click(&mut app, "Full body");
    assert!(app.theme.battery == original.battery && super::load() == original);
    click(&mut app, "Cancel preset");
    assert!(app.theme.battery == original.battery && super::load() == original);
    click(&mut app, "Headset + controllers");
    click(&mut app, "Apply preset");
    let mut expected = original;
    expected.battery.enabled = true;
    expected.battery.excluded = [false, false, true];
    assert!(super::load() == expected);
    assert!(app.theme.compact && app.theme.battery == expected.battery);
    let restarted = App::new(&Context::default());
    assert!(restarted.theme.battery == expected.battery);

    click(&mut app, "Headset only");
    click(
        &mut app,
        "Reset included thresholds to 20% low and 10% critical",
    );
    assert!(super::load() == expected);
    click(&mut app, "Apply preset");
    expected.battery.excluded = [false, true, true];
    expected.battery.headset = super::battery::Thresholds::default();
    assert!(super::load() == expected);
}

#[test]
fn headset_guide_requires_one_explicit_send_and_visual_confirmation() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.theme.battery.enabled = false;
    app.live = true;
    let palette = Palette::new(&app.theme);
    let _ = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| app.headset_test_controls(ui, palette));
    });
    assert!(app.pending.is_none());
    app.live = false;
    app.send_headset_test(|_| panic!("Live transport is off"));
    assert!(app.pending.is_none());

    app.live = true;
    app.last_id = Some("original".into());
    let (tx, rx) = std::sync::mpsc::channel();
    app.send_headset_test(|payload| {
        assert_eq!(payload["title"], "Refract Companion headset test");
        assert!(payload.get("id").is_none());
        rx
    });
    app.send_headset_test(|_| panic!("duplicate send while pending"));
    tx.send(Ok(("test-id".into(), None))).unwrap();
    app.service();
    assert!(matches!(
        app.headset_test,
        HeadsetTest::Finished { transport: Ok(()), seen: None }
    ));
    assert_eq!(app.last_id.as_deref(), Some("original"));
    app.send_headset_test(|_| panic!("duplicate send after acknowledgement"));
}

#[test]
fn resetting_failed_headset_test_waits_for_another_explicit_send() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.theme.battery.enabled = false;
    app.live = true;
    app.last_id = Some("original".into());
    let mut sends = 0;
    let (tx, rx) = std::sync::mpsc::channel();
    app.send_headset_test(|_| {
        sends += 1;
        rx
    });
    tx.send(Err("Connection failed".into())).unwrap();
    app.service();

    let palette = Palette::new(&app.theme);
    let frame = |app: &mut App, events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(700., 500.))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .show(ctx, |ui| app.headset_test_controls(ui, palette));
            },
        )
    };
    frame(&mut app, vec![]);
    let pos = frame(&mut app, vec![])
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.text() == "Run another test" => {
                Some(text.pos + text.galley.size() / 2.)
            }
            _ => None,
        })
        .expect("reset button after a failed send");
    frame(&mut app, vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(
            &mut app,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }],
        );
    }
    frame(&mut app, vec![]);
    assert!(matches!(app.headset_test, HeadsetTest::Ready));
    assert!(app.pending.is_none());
    assert_eq!(sends, 1);

    app.live = false;
    app.send_headset_test(|_| panic!("Live transport is off"));
    app.live = true;
    let (_tx, rx) = std::sync::mpsc::channel();
    app.send_headset_test(|_| {
        sends += 1;
        rx
    });
    app.send_headset_test(|_| panic!("duplicate send"));
    assert_eq!(sends, 2);
    assert!(app.pending.is_some());
    assert_eq!(app.last_id.as_deref(), Some("original"));
}
