//! Effect calculation: preset + elapsed time -> colors for both zones. No device access.

use std::time::Duration;

use crate::device::Rgb;

#[derive(Debug, PartialEq, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum Effect {
    Solid,
    Breathing,
    Cycle,
    Rainbow,
}

/// Colors of a preset: one list for both zones, or one list per zone (upper, lower).
#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Colors {
    Same(Vec<Rgb>),
    PerZone(Vec<Rgb>, Vec<Rgb>),
}

/// `speed` 1..=100, `brightness` 0..=100 (percent).
#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
pub struct Preset {
    pub effect: Effect,
    pub speed: u8,
    pub brightness: u8,
    pub colors: Colors,
}

/// Colors (upper, lower) the preset shows after `elapsed`.
pub fn colors(preset: &Preset, elapsed: Duration) -> (Rgb, Rgb) {
    let (upper, lower) = match &preset.colors {
        Colors::Same(c) => (c, c),
        Colors::PerZone(u, l) => (u, l),
    };
    let periods = elapsed.as_secs_f64() / period(preset.speed);
    let phase = periods.fract();
    let brightness = preset.brightness.min(100) as f64 / 100.0;
    let zone = |list: &[Rgb]| {
        let first = list.first().copied().unwrap_or_default();
        let c = match preset.effect {
            Effect::Solid => first,
            Effect::Breathing => scale(first, (1.0 + (std::f64::consts::TAU * phase).cos()) / 2.0),
            Effect::Cycle if list.is_empty() => first,
            Effect::Cycle => {
                let i = periods as usize % list.len();
                mix(list[i], list[(i + 1) % list.len()], phase)
            }
            Effect::Rainbow => hue(phase),
        };
        scale(c, brightness)
    };
    (zone(upper), zone(lower))
}

/// Seconds per period: speed 100 -> 1 s, speed 1 -> 20 s.
fn period(speed: u8) -> f64 {
    let s = speed.clamp(1, 100) as f64;
    20.0 - 19.0 * (s - 1.0) / 99.0
}

/// Fully saturated color at hue `h` (0..1 = 0..360°).
fn hue(h: f64) -> Rgb {
    let x = h * 6.0;
    // Each channel ramps up and down around its own center hue (red 0/6, green 2/6, blue 4/6).
    let channel = |center: f64| {
        let d = (x - center).rem_euclid(6.0);
        let d = d.min(6.0 - d); // distance on the hue circle, 0..3
        ((2.0 - d).clamp(0.0, 1.0) * 255.0).round() as u8
    };
    [channel(0.0), channel(2.0), channel(4.0)]
}

/// Linear blend from `a` (t = 0) to `b` (t = 1).
fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    std::array::from_fn(|i| (a[i] as f64 + (b[i] as f64 - a[i] as f64) * t).round() as u8)
}

fn scale(c: Rgb, f: f64) -> Rgb {
    c.map(|v| (v as f64 * f).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb = [255, 0, 0];
    const BLUE: Rgb = [0, 0, 255];

    fn preset(effect: Effect, speed: u8, brightness: u8, colors: Colors) -> Preset {
        Preset { effect, speed, brightness, colors }
    }

    fn at(p: &Preset, secs: f64) -> (Rgb, Rgb) {
        colors(p, Duration::from_secs_f64(secs))
    }

    #[test]
    fn solid_shows_zone_colors_scaled_by_brightness() {
        let p = preset(Effect::Solid, 50, 100, Colors::PerZone(vec![RED], vec![BLUE]));
        assert_eq!(at(&p, 0.0), (RED, BLUE));
        assert_eq!(at(&p, 7.3), (RED, BLUE));

        let p = preset(Effect::Solid, 50, 50, Colors::Same(vec![[200, 100, 10]]));
        assert_eq!(at(&p, 0.0), ([100, 50, 5], [100, 50, 5]));

        let p = preset(Effect::Solid, 50, 0, Colors::Same(vec![RED]));
        assert_eq!(at(&p, 0.0), ([0, 0, 0], [0, 0, 0]));
    }

    // Speed 100 = one period per second, speed 1 = one period per 20 seconds.

    #[test]
    fn breathing_fades_to_dark_and_back_once_per_period() {
        let p = preset(Effect::Breathing, 100, 100, Colors::PerZone(vec![RED], vec![BLUE]));
        assert_eq!(at(&p, 0.0), (RED, BLUE));
        assert_eq!(at(&p, 0.25), ([128, 0, 0], [0, 0, 128]));
        assert_eq!(at(&p, 0.5), ([0, 0, 0], [0, 0, 0]));
        assert_eq!(at(&p, 1.0), (RED, BLUE));

        let slow = preset(Effect::Breathing, 1, 100, Colors::Same(vec![RED]));
        assert_eq!(at(&slow, 0.5).0, [253, 0, 0]); // (1 + cos(2π · 0.5/20)) / 2 · 255 ≈ 253.4
        assert_eq!(at(&slow, 10.0).0, [0, 0, 0]);
    }

    #[test]
    fn cycle_fades_through_the_list_one_color_per_period() {
        let green = [0, 255, 0];
        let p = preset(Effect::Cycle, 100, 100, Colors::PerZone(vec![RED, BLUE], vec![RED, green, BLUE]));
        assert_eq!(at(&p, 0.0), (RED, RED));
        assert_eq!(at(&p, 0.5), ([128, 0, 128], [128, 128, 0]));
        assert_eq!(at(&p, 1.0), (BLUE, green));
        assert_eq!(at(&p, 2.0), (RED, BLUE));
        assert_eq!(at(&p, 3.0), (BLUE, RED));

        let dim = preset(Effect::Cycle, 100, 50, Colors::Same(vec![RED, BLUE]));
        assert_eq!(at(&dim, 1.0), ([0, 0, 128], [0, 0, 128]));
    }

    #[test]
    fn rainbow_runs_through_all_hues_once_per_period_ignoring_colors() {
        let p = preset(Effect::Rainbow, 100, 100, Colors::Same(vec![]));
        assert_eq!(at(&p, 0.0), (RED, RED));
        assert_eq!(at(&p, 0.125).0, [255, 191, 0]); // 45°: green at 0.75
        assert_eq!(at(&p, 1.0 / 6.0).0, [255, 255, 0]);
        assert_eq!(at(&p, 1.0 / 3.0).0, [0, 255, 0]);
        assert_eq!(at(&p, 0.5).0, [0, 255, 255]);
        assert_eq!(at(&p, 2.0 / 3.0).0, [0, 0, 255]);

        let dim = preset(Effect::Rainbow, 100, 50, Colors::Same(vec![BLUE]));
        assert_eq!(at(&dim, 0.0), ([128, 0, 0], [128, 0, 0]));
    }
}
