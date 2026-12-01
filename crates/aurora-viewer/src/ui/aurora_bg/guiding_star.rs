//! Year-end holiday guiding star over the login sky.
//!
//! Active from December 1 through January 6 (local date), never when
//! "Reduce animations" is enabled. `AURORA_LOGIN_STAR=1|0` forces it on or off
//! for a launch.
//!
//! Trajectory per cycle:
//! 1. Starts at the bottom-right and sweeps clockwise along a wide ellipse up
//!    to the top of the screen while its brightness grows.
//! 2. Pauses at the top for a few moments, twinkling with festive colors.
//! 3. Continues down along the ellipse toward the middle-right of the screen
//!    while dimming until it disappears.
//! 4. Waits briefly off-screen and repeats.

use super::{glow, radial_glow_shape, v};
use crate::theme::Palette;
use egui::epaint::Mesh;
use egui::{Color32, Pos2, Rect, Shape, Vec2};
use std::f32::consts::PI;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const RECHECK: Duration = Duration::from_secs(60);

/// Duration (seconds) of each phase in one full cycle.
const ASCENT_S: f32 = 5.4;
const APEX_PAUSE_S: f32 = 2.8;
const DESCENT_S: f32 = 4.2;
const REST_S: f32 = 6.6;
const CYCLE_S: f32 = ASCENT_S + APEX_PAUSE_S + DESCENT_S + REST_S;

/// Ellipse angles (radians, screen coordinates where +y is down):
/// - `THETA_START`: bottom-right footer
/// - `THETA_TOP`: top apex (270° = 1.5 * PI)
/// - `THETA_END`: middle-right (360° = 2.0 * PI)
const THETA_START: f32 = 0.28 * PI;
const THETA_TOP: f32 = 1.50 * PI;
const THETA_END: f32 = 2.00 * PI;

#[derive(Clone, Copy)]
struct State {
    season: bool,
    checked: Instant,
    on: bool,
}

fn state_id() -> egui::Id {
    egui::Id::unique("aurora_bg_guiding_star")
}

/// Holiday season: December 1 through January 6 (Epiphany / end of year-end holidays).
pub fn in_season(month: u32, day: u32) -> bool {
    month == 12 || (month == 1 && (1..=6).contains(&day))
}

fn parse_forced(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" => Some(true),
        "0" | "off" | "false" => Some(false),
        _ => None,
    }
}

fn forced() -> Option<bool> {
    static FORCED: OnceLock<Option<bool>> = OnceLock::new();
    *FORCED.get_or_init(|| std::env::var("AURORA_LOGIN_STAR").ok().as_deref().and_then(parse_forced))
}

fn season_now() -> bool {
    use chrono::Datelike;
    forced().unwrap_or_else(|| {
        let now = chrono::Local::now();
        in_season(now.month(), now.day())
    })
}

/// Once per frame, from the app: whether the guiding star is active.
pub fn update(ctx: &egui::Context, reduce_motion: bool) {
    let now = Instant::now();
    let last = ctx.data(|d| d.get_temp::<State>(state_id()));
    let (season, checked) = match last {
        Some(s) if now.duration_since(s.checked) < RECHECK => (s.season, s.checked),
        _ => (season_now(), now),
    };
    let on = season && !reduce_motion;
    if last.is_none_or(|s| s.season != season || s.on != on || s.checked != checked) {
        ctx.data_mut(|d| d.insert_temp(state_id(), State { season, checked, on }));
    }
}

/// Visibility factor (1.0 during the holiday season when animations are enabled, 0.0 otherwise).
pub fn amount(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp::<State>(state_id())).is_some_and(|s| s.on) as u8 as f32
}

#[derive(Clone, Copy, Debug)]
struct Sample {
    theta: f32,
    pos: Pos2,
    brightness: f32,
    trail_factor: f32,
    twinkle: f32,
    color: Color32,
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn ellipse_point(rect: Rect, theta: f32) -> Pos2 {
    let cx = rect.left() + rect.width() * 0.54;
    let cy = rect.top() + rect.height() * 0.50;
    let rx = rect.width() * 0.37;
    let ry = rect.height() * 0.39;
    Pos2::new(cx + rx * theta.cos(), cy + ry * theta.sin())
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

fn festive_color(phase_s: f32) -> Color32 {
    const PALETTE: [Color32; 5] = [
        Color32::from_rgb(255, 224, 130), // warm gold
        Color32::from_rgb(130, 232, 255), // ice cyan
        Color32::from_rgb(212, 148, 255), // aurora violet
        Color32::from_rgb(255, 148, 200), // rose starlight
        Color32::from_rgb(138, 255, 198), // festive emerald
    ];
    let scaled = (phase_s * 1.9).rem_euclid(PALETTE.len() as f32);
    let idx = scaled.floor() as usize;
    let next = (idx + 1) % PALETTE.len();
    lerp_color(PALETTE[idx], PALETTE[next], scaled - idx as f32)
}

fn sample(rect: Rect, t: f32) -> Option<Sample> {
    let cycle_t = t.rem_euclid(CYCLE_S);
    let warm_gold = Color32::from_rgb(255, 232, 168);

    if cycle_t < ASCENT_S {
        let u = cycle_t / ASCENT_S;
        let eased = smoothstep(0.0, 1.0, u);
        let theta = THETA_START + (THETA_TOP - THETA_START) * eased;
        let pos = ellipse_point(rect, theta);
        // Smooth fade-in at start, steadily growing brighter toward the top.
        let fade_in = smoothstep(0.0, 0.14, u);
        let brightness = fade_in * (0.28 + 0.72 * eased);
        let trail_factor = fade_in * (1.0 - smoothstep(0.88, 1.0, u) * 0.45);
        Some(Sample {
            theta,
            pos,
            brightness,
            trail_factor,
            twinkle: 0.0,
            color: warm_gold,
        })
    } else if cycle_t < ASCENT_S + APEX_PAUSE_S {
        let p = cycle_t - ASCENT_S;
        let u = p / APEX_PAUSE_S;
        let base = ellipse_point(rect, THETA_TOP);
        // Subtle living hover at the top apex.
        let pos = Pos2::new(base.x + (p * 2.4).sin() * 2.0, base.y + (p * 3.1).cos() * 1.5);
        // Lively multi-frequency blink/twinkle while paused at the top.
        let pulse = 0.5 + 0.5 * ((p * 11.5).sin() * 0.65 + (p * 19.0).cos() * 0.35);
        let envelope = smoothstep(0.0, 0.12, u) * (1.0 - smoothstep(0.88, 1.0, u));
        let brightness = 0.92 + 0.34 * pulse;
        let color = lerp_color(warm_gold, festive_color(p), 0.35 + 0.65 * envelope);
        let trail_factor = (1.0 - smoothstep(0.0, 0.25, u)) * 0.55;
        Some(Sample {
            theta: THETA_TOP,
            pos,
            brightness,
            trail_factor,
            twinkle: pulse,
            color,
        })
    } else if cycle_t < ASCENT_S + APEX_PAUSE_S + DESCENT_S {
        let p = cycle_t - ASCENT_S - APEX_PAUSE_S;
        let u = p / DESCENT_S;
        let eased = smoothstep(0.0, 1.0, u);
        let theta = THETA_TOP + (THETA_END - THETA_TOP) * eased;
        let pos = ellipse_point(rect, theta);
        // Dimming smoothly until it disappears at the middle-right.
        let brightness = (1.0 - eased) * (1.0 - smoothstep(0.75, 1.0, u) * 0.35);
        let color = lerp_color(festive_color(APEX_PAUSE_S), warm_gold, smoothstep(0.0, 0.35, u));
        let trail_factor = (1.0 - eased) * smoothstep(0.0, 0.15, u);
        Some(Sample {
            theta,
            pos,
            brightness,
            trail_factor,
            twinkle: 0.0,
            color,
        })
    } else {
        None
    }
}

fn star_ray_mesh(center: Pos2, angle: f32, length: f32, half_width: f32, color: Color32, intensity: f32) -> Shape {
    let dir = Vec2::new(angle.cos(), angle.sin());
    let perp = Vec2::new(-dir.y, dir.x);
    let tip_a = center + dir * length;
    let tip_b = center - dir * length;
    let side_a = center + perp * half_width;
    let side_b = center - perp * half_width;

    let mut m = Mesh::default();
    m.vertices.push(v(center, glow(color, intensity)));
    m.vertices.push(v(tip_a, Color32::TRANSPARENT));
    m.vertices.push(v(side_a, Color32::TRANSPARENT));
    m.vertices.push(v(tip_b, Color32::TRANSPARENT));
    m.vertices.push(v(side_b, Color32::TRANSPARENT));
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    m.add_triangle(0, 3, 4);
    m.add_triangle(0, 4, 1);
    Shape::mesh(m)
}

/// Paints the guiding star over the login sky when `amount > 0`.
pub fn paint(painter: &egui::Painter, _p: &Palette, rect: Rect, t: f32, amount: f32) {
    let a = amount.clamp(0.0, 1.0);
    if a <= 0.0 || !rect.is_positive() {
        return;
    }
    let Some(s) = sample(rect, t) else {
        return;
    };
    let b = (s.brightness * a).clamp(0.0, 1.35);
    if b <= 0.01 {
        return;
    }

    let scale = (rect.width().min(rect.height()) / 900.0).clamp(0.65, 1.35);

    // 1. Luminous stardust trail along the ellipse behind the star.
    if s.trail_factor > 0.01 {
        const TRAIL_STEPS: usize = 18;
        let max_arc = 0.28_f32;
        for i in 1..=TRAIL_STEPS {
            let frac = i as f32 / TRAIL_STEPS as f32;
            let trail_theta = s.theta - max_arc * frac;
            if trail_theta < THETA_START {
                break;
            }
            let pos = ellipse_point(rect, trail_theta);
            let falloff = (1.0 - frac).powf(2.2) * s.trail_factor * b;
            let radius = (11.0 * (1.0 - frac * 0.72) + 2.5) * scale;
            painter.add(radial_glow_shape(pos, radius, s.color, (0.34 * falloff).min(0.65)));
        }
    }

    // 2. Soft outer celestial halo.
    let halo_r = (26.0 + 30.0 * b + 12.0 * s.twinkle) * scale;
    painter.add(radial_glow_shape(s.pos, halo_r, s.color, (0.42 * b).min(0.75)));

    // 3. Inner bright aura.
    let inner_r = (9.0 + 10.0 * b + 4.0 * s.twinkle) * scale;
    painter.add(radial_glow_shape(s.pos, inner_r, Color32::WHITE, (0.68 * b).min(0.95)));

    // 4. Four primary cross rays + four diagonal shimmer rays.
    let main_len = (16.0 + 26.0 * b + 12.0 * s.twinkle) * scale;
    let main_w = (2.4 + 1.4 * b) * scale;
    let diag_len = main_len * 0.56;
    let diag_w = main_w * 0.75;
    let rot = if s.twinkle > 0.0 { (t * 0.55).sin() * 0.14 } else { 0.0 };

    painter.add(star_ray_mesh(s.pos, rot, main_len, main_w, s.color, (0.85 * b).min(1.0)));
    painter.add(star_ray_mesh(
        s.pos,
        rot + PI * 0.5,
        main_len,
        main_w,
        s.color,
        (0.85 * b).min(1.0),
    ));
    painter.add(star_ray_mesh(
        s.pos,
        rot + PI * 0.25,
        diag_len,
        diag_w,
        Color32::WHITE,
        (0.58 * b).min(0.9),
    ));
    painter.add(star_ray_mesh(
        s.pos,
        rot + PI * 0.75,
        diag_len,
        diag_w,
        Color32::WHITE,
        (0.58 * b).min(0.9),
    ));

    // 5. Crisp star core.
    let core_r = (2.2 + 2.0 * b + 0.8 * s.twinkle) * scale;
    painter.circle_filled(s.pos, core_r, glow(Color32::WHITE, b.min(1.0)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holiday_season_runs_from_december_1_through_january_6() {
        assert!(!in_season(11, 30));
        assert!(in_season(12, 1));
        assert!(in_season(12, 25));
        assert!(in_season(12, 31));
        assert!(in_season(1, 1));
        assert!(in_season(1, 6));
        assert!(!in_season(1, 7));
        assert!(!in_season(6, 15));
    }

    #[test]
    fn trajectory_starts_bottom_right_pauses_at_top_and_ends_middle_right() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));

        let start = sample(rect, 0.05).expect("visible at start");
        assert!(start.pos.x > rect.width() * 0.65, "starts on the right: {:?}", start.pos);
        assert!(start.pos.y > rect.height() * 0.70, "starts near bottom: {:?}", start.pos);

        let mid_ascent = sample(rect, ASCENT_S * 0.5).expect("visible mid-ascent");
        assert!(mid_ascent.brightness > start.brightness, "brightens during ascent");

        let apex_a = sample(rect, ASCENT_S + 0.6).expect("visible at apex");
        let apex_b = sample(rect, ASCENT_S + 1.6).expect("still at apex");
        assert!(apex_a.pos.y < rect.height() * 0.16, "reaches top of screen: {:?}", apex_a.pos);
        assert!(apex_a.pos.distance(apex_b.pos) < 8.0, "pauses at top");
        assert_ne!(apex_a.color, apex_b.color, "cycles festive colors at apex");

        let end_descent = sample(rect, ASCENT_S + APEX_PAUSE_S + DESCENT_S * 0.95).expect("visible near end");
        assert!(end_descent.pos.x > rect.width() * 0.85, "ends on the right: {:?}", end_descent.pos);
        assert!(
            (0.40 * rect.height()..=0.58 * rect.height()).contains(&end_descent.pos.y),
            "ends near vertical middle: {:?}",
            end_descent.pos
        );
        assert!(end_descent.brightness < apex_a.brightness * 0.25, "dims toward end of ellipse");

        assert!(sample(rect, ASCENT_S + APEX_PAUSE_S + DESCENT_S + 1.0).is_none(), "rests before repeating");
        assert!(sample(rect, CYCLE_S + 0.05).is_some(), "repeats after cycle");
    }
}
