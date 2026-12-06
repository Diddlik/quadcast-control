//! Effect calculation: preset + elapsed time -> colors for both zones. No device access.

use std::{f64::consts::TAU, time::Duration};

use crate::device::Rgb;

#[derive(Debug, PartialEq, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum Effect {
    Solid,
    Breathing,
    /// Rainbow was the same as Cycle and is gone; stored presets with it load as Cycle.
    #[serde(alias = "Rainbow")]
    Cycle,
    Confetti,
    Sun,
    Twilight,
}

/// Colors seen in NGENUITY's Twilight.
const TWILIGHT: [Rgb; 7] = [
    [0xC1, 0xC6, 0x5D],
    [0xEA, 0x8E, 0x3D],
    [0xAA, 0x46, 0x43],
    [0x64, 0x55, 0xFE],
    [0xF3, 0x79, 0xF1],
    [0xFA, 0xB6, 0xB2],
    [0xDE, 0x89, 0x13],
];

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

/// Colors (upper, lower) the preset shows after `elapsed`. `seed` picks the random colors of
/// Confetti and Twilight, so the same seed always gives the same colors.
pub fn colors(preset: &Preset, elapsed: Duration, seed: u64) -> (Rgb, Rgb) {
    let (upper, lower) = match &preset.colors {
        Colors::Same(c) => (c, c),
        Colors::PerZone(u, l) => (u, l),
    };
    // Seconds at the default speed 50, where the periods match those measured from NGENUITY:
    // Breathing 2.3 s, Cycle 4 s, Confetti fades 0.5 to 1 s, Sun flickers about once a second.
    let t = elapsed.as_secs_f64() * speed_factor(preset.speed);
    let brightness = preset.brightness.min(100) as f64 / 100.0;
    // Confetti, Sun and Twilight run each zone (0 upper, 1 lower) on its own timing.
    let zone = |list: &[Rgb], z: u64| {
        let first = list.first().copied().unwrap_or_default();
        let c = match preset.effect {
            Effect::Solid => first,
            Effect::Breathing => scale(first, (1.0 + (TAU * t / 2.3).cos()) / 2.0),
            Effect::Cycle => hue((t / 4.0).fract()),
            Effect::Confetti => {
                // Upper zone 0.7 s per fade, lower 0.9 s, so the zones drift apart.
                let segment = t / [0.7, 0.9][z as usize];
                let k = segment as u64;
                mix(pastel(random(seed, z, k)), pastel(random(seed, z, k + 1)), segment.fract())
            }
            Effect::Sun => [0xFF, (136.0 + 40.0 * (TAU * (t + z as f64 / 3.0)).sin()).round() as u8, 0],
            Effect::Twilight => {
                // Fade in 1 s, hold (1.5 s upper, 1.9 s lower), fade out 1 s, next color.
                let len = [3.5, 3.9][z as usize];
                let k = (t / len) as u64;
                let pos = t - k as f64 * len;
                let color = TWILIGHT[(random(seed, z, k) % TWILIGHT.len() as u64) as usize];
                scale(color, pos.min(len - pos).clamp(0.0, 1.0))
            }
        };
        scale(c, brightness)
    };
    (zone(upper, 0), zone(lower, 1))
}

/// How much faster than at the default speed 50: speed 100 -> 4x, speed 1 -> about 1/4.
fn speed_factor(speed: u8) -> f64 {
    2f64.powf((speed.clamp(1, 100) as f64 - 50.0) / 25.0)
}

/// Random number for segment `k` of zone `z` (splitmix64 of the inputs).
fn random(seed: u64, z: u64, k: u64) -> u64 {
    let mix = |x: u64| {
        let x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^ (x >> 31)
    };
    mix(mix(mix(seed) ^ z) ^ k)
}

/// A random hue, mixed with up to 60 % white like NGENUITY's often pastel Confetti colors.
fn pastel(r: u64) -> Rgb {
    let unit = |bits: u64| (bits & 0xFFFF_FFFF) as f64 / u32::MAX as f64;
    mix(hue(unit(r)), [255; 3], 0.6 * unit(r >> 32))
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
    const BLACK: Rgb = [0, 0, 0];

    fn preset(effect: Effect, speed: u8, brightness: u8, colors: Colors) -> Preset {
        Preset { effect, speed, brightness, colors }
    }

    fn at(p: &Preset, secs: f64) -> (Rgb, Rgb) {
        colors(p, Duration::from_secs_f64(secs), 7)
    }

    #[test]
    fn solid_shows_zone_colors_scaled_by_brightness() {
        let p = preset(Effect::Solid, 50, 100, Colors::PerZone(vec![RED], vec![BLUE]));
        assert_eq!(at(&p, 0.0), (RED, BLUE));
        assert_eq!(at(&p, 7.3), (RED, BLUE));

        let p = preset(Effect::Solid, 50, 50, Colors::Same(vec![[200, 100, 10]]));
        assert_eq!(at(&p, 0.0), ([100, 50, 5], [100, 50, 5]));

        let p = preset(Effect::Solid, 50, 0, Colors::Same(vec![RED]));
        assert_eq!(at(&p, 0.0), (BLACK, BLACK));
    }

    // Speed 50 is the default and gives the periods measured in NGENUITY; speed 100 is 4x faster.

    #[test]
    fn breathing_fades_to_dark_and_back_every_2_3_seconds_at_default_speed() {
        let p = preset(Effect::Breathing, 50, 100, Colors::PerZone(vec![RED], vec![BLUE]));
        assert_eq!(at(&p, 0.0), (RED, BLUE));
        assert_eq!(at(&p, 0.575), ([128, 0, 0], [0, 0, 128]));
        assert_eq!(at(&p, 1.15), (BLACK, BLACK));
        assert_eq!(at(&p, 2.3), (RED, BLUE));

        let fast = preset(Effect::Breathing, 100, 100, Colors::Same(vec![RED]));
        assert_eq!(at(&fast, 0.2875).0, BLACK);
        let slow = preset(Effect::Breathing, 1, 100, Colors::Same(vec![RED]));
        assert!(at(&slow, 1.15).0[0] > 200);
    }

    #[test]
    fn cycle_runs_through_all_hues_every_4_seconds_ignoring_colors() {
        let p = preset(Effect::Cycle, 50, 100, Colors::PerZone(vec![BLUE], vec![]));
        assert_eq!(at(&p, 0.0), (RED, RED));
        assert_eq!(at(&p, 0.5).0, [255, 191, 0]); // 45°: green at 0.75
        assert_eq!(at(&p, 4.0 / 6.0).0, [255, 255, 0]);
        assert_eq!(at(&p, 4.0 / 3.0), ([0, 255, 0], [0, 255, 0]));
        assert_eq!(at(&p, 2.0).0, [0, 255, 255]);
        assert_eq!(at(&p, 8.0 / 3.0).0, BLUE);
        assert_eq!(at(&p, 4.0).0, RED);

        let dim = preset(Effect::Cycle, 50, 50, Colors::Same(vec![]));
        assert_eq!(at(&dim, 0.0), ([128, 0, 0], [128, 0, 0]));
    }

    #[test]
    fn stored_rainbow_presets_load_as_cycle() {
        let p: Preset = serde_json::from_str(r#"{"effect":"Rainbow","speed":50,"brightness":100,"colors":{"same":[]}}"#).unwrap();
        assert_eq!(p.effect, Effect::Cycle);
    }

    /// Frames as the device thread sends them, 10 per second.
    fn frames(p: &Preset, seed: u64, secs: f64) -> Vec<(Rgb, Rgb)> {
        (0..(secs * 10.0) as u32).map(|i| colors(p, Duration::from_millis(i as u64 * 100), seed)).collect()
    }

    #[test]
    fn sun_flickers_orange_to_yellow_every_second_with_zones_offset() {
        let p = preset(Effect::Sun, 50, 100, Colors::Same(vec![BLUE]));
        let f = frames(&p, 7, 3.0);
        for &(u, l) in &f {
            for c in [u, l] {
                assert_eq!((c[0], c[2]), (0xFF, 0), "{c:?}");
                assert!((0x60..=0xB0).contains(&c[1]), "{c:?}");
            }
            assert_ne!(u, l, "zones differ in every frame");
        }
        assert_eq!(f[3], f[13], "repeats after 1 s");
        let greens: Vec<u8> = f.iter().map(|(u, _)| u[1]).collect();
        assert!(greens.iter().max().unwrap() - greens.iter().min().unwrap() > 0x40);

        let dim = preset(Effect::Sun, 50, 50, Colors::Same(vec![]));
        assert_eq!(at(&dim, 0.0).0[0], 128);
    }

    #[test]
    fn confetti_fades_each_zone_linearly_to_random_colors() {
        let p = preset(Effect::Confetti, 50, 100, Colors::Same(vec![]));
        let f = frames(&p, 7, 20.0);
        assert_eq!(f, frames(&p, 7, 20.0), "same seed, same colors");
        assert_ne!(f, frames(&p, 8, 20.0), "other seed, other colors");
        assert!(f.iter().filter(|(u, l)| u != l).count() > 190, "zones independent");

        // One segment of the upper zone: linear fade from its start color to its target.
        let (a, m, b) = (at(&p, 0.7).0, at(&p, 1.05).0, at(&p, 1.4).0);
        assert_ne!(a, b);
        for i in 0..3 {
            assert!((m[i] as i32 - (a[i] as i32 + b[i] as i32) / 2).abs() <= 1, "{a:?} {m:?} {b:?}");
        }
        // Many different colors over time.
        let mut seen: Vec<Rgb> = (0..30).map(|k| at(&p, k as f64 * 0.7).0).collect();
        seen.dedup();
        assert!(seen.len() > 25);
    }

    #[test]
    fn twilight_holds_random_colors_and_fades_through_black_per_zone() {
        let p = preset(Effect::Twilight, 50, 100, Colors::Same(vec![]));
        assert_eq!(frames(&p, 7, 30.0), frames(&p, 7, 30.0), "same seed, same colors");
        assert_ne!(frames(&p, 7, 30.0), frames(&p, 8, 30.0), "other seed, other colors");

        // Upper zone: fade in 1 s, hold 1.5 s, fade out 1 s, then the next color.
        let up = |secs: f64| at(&p, secs).0;
        assert_eq!(up(0.0), BLACK);
        let held = up(1.2);
        assert!(TWILIGHT.contains(&held), "{held:?}");
        assert_eq!(up(2.4), held);
        assert!(up(0.5).iter().zip(held).all(|(&v, h)| v < h || h == 0));
        assert_eq!(up(3.5), BLACK);
        assert!(TWILIGHT.contains(&up(4.8)));

        // Zones run independently: they differ most of the time, but are sometimes both dark.
        let f = frames(&p, 7, 120.0);
        assert!(f.iter().filter(|(u, l)| u != l).count() > 1000);
        let dark = |c: Rgb| c.iter().all(|&v| v < 40);
        assert!(f.iter().any(|&(u, l)| dark(u) && dark(l)));
    }
}
