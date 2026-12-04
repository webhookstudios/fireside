//! What shows behind music: a slow warm glow with drifting embers, the glow alone
//! behind the cover art, or plain.

use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Shape, Ui, pos2, vec2};

use crate::app::App;

const MOST: usize = 46;

struct Spark {
    at: Pos2,
    rise: f32,
    sway: f32,
    phase: f32,
    radius: f32,
    age: f32,
    span: f32,
}

#[derive(Default)]
pub struct Hearth {
    sparks: Vec<Spark>,
    time: f32,
    last: Option<Instant>,
    seed: u64,
}

impl Hearth {
    /// A number from 0 to 1; embers only need to look unplanned.
    fn chance(&mut self) -> f32 {
        let mut x = self.seed | 0x9e37_79b9;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.seed = x;
        (x % 10_000) as f32 / 10_000.0
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.chance()
    }

    fn advance(&mut self, size: egui::Vec2) {
        let now = Instant::now();
        let step = self.last.map_or(0.0, |last| (now - last).as_secs_f32().min(0.1));
        self.last = Some(now);
        self.time += step;
        if self.sparks.len() < MOST && self.chance() < step * 14.0 {
            let spread = (self.chance() + self.chance() + self.chance() - 1.5) * size.x * 0.24;
            let spark = Spark {
                at: pos2(size.x / 2.0 + spread, size.y + 6.0),
                rise: self.between(26.0, 70.0),
                sway: self.between(0.6, 1.8),
                phase: self.between(0.0, TAU),
                radius: self.between(1.2, 3.2),
                age: 0.0,
                span: self.between(4.0, 9.0),
            };
            self.sparks.push(spark);
        }
        for spark in &mut self.sparks {
            spark.age += step;
            spark.at.y -= spark.rise * step;
            spark.at.x += (self.time * spark.sway + spark.phase).sin() * 14.0 * step;
        }
        self.sparks.retain(|s| s.age < s.span && s.at.y > -10.0);
    }
}

/// A soft round light, brightest in the middle.
fn glow(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32, strength: f32) {
    const SIDES: u32 = 40;
    let middle = Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (strength.clamp(0.0, 1.0) * 255.0) as u8,
    );
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, middle);
    for i in 0..SIDES {
        let angle = TAU * i as f32 / SIDES as f32;
        mesh.colored_vertex(
            center + radius * vec2(angle.cos(), angle.sin()),
            Color32::TRANSPARENT,
        );
    }
    for i in 0..SIDES {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % SIDES);
    }
    painter.add(Shape::mesh(mesh));
}

/// Paints the backdrop over `rect`, which already has the stage color. Embers drift
/// only while `playing`.
pub fn paint(app: &mut App, ui: &Ui, rect: Rect, playing: bool) {
    if app.settings.backdrop == "plain" {
        return;
    }
    let embers = app.settings.backdrop == "embers";
    let (accent, light) = (app.palette.accent_bg, app.palette.accent);
    if embers && playing {
        app.hearth.advance(rect.size());
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    } else {
        app.hearth.last = None;
    }
    let hearth = &app.hearth;
    let time = hearth.time;
    let breathe = 0.5 + 0.5 * (time * 0.7).sin();
    let painter = ui.painter().with_clip_rect(rect);
    let reach = rect.width().max(rect.height());
    let at = |x: f32, y: f32| rect.min + vec2(rect.width() * x, rect.height() * y);
    glow(
        &painter,
        at(0.5, 1.05),
        reach * (0.62 + 0.04 * breathe),
        accent,
        0.55,
    );
    glow(
        &painter,
        at(0.42 + 0.05 * (time * 0.31).sin(), 0.98),
        reach * 0.38,
        light,
        0.22 + 0.08 * breathe,
    );
    if !embers {
        return;
    }
    for spark in &hearth.sparks {
        let life = (std::f32::consts::PI * (spark.age / spark.span).min(1.0)).sin();
        let here = rect.min + spark.at.to_vec2();
        glow(&painter, here, spark.radius * 3.0, light, 0.9 * life);
    }
}
