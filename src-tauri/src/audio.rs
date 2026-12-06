//! Audio controls: Mic volume (FU 10, capture endpoint) and Headphone volume (FU 9, render endpoint).

/// Slider position (0..=100) to dB, linear between the endpoint's limits.
pub fn slider_to_db(pos: u8, min_db: f32, max_db: f32) -> f32 {
    min_db + (max_db - min_db) * f32::from(pos.min(100)) / 100.0
}

/// dB to the nearest slider position (0..=100), clamped to the endpoint's limits.
pub fn db_to_slider(db: f32, min_db: f32, max_db: f32) -> u8 {
    if max_db <= min_db {
        return 0;
    }
    ((db - min_db) / (max_db - min_db) * 100.0).round().clamp(0.0, 100.0) as u8
}

/// Whether a Windows endpoint name belongs to the QuadCast S, e.g. "Microphone (HyperX QuadCast S)".
pub fn is_quadcast(name: &str) -> bool {
    name.contains("HyperX QuadCast S")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_ends_and_middle_map_to_db_range() {
        assert_eq!(slider_to_db(0, -40.0, -3.0), -40.0);
        assert_eq!(slider_to_db(100, -40.0, -3.0), -3.0);
        assert_eq!(slider_to_db(50, -40.0, 0.0), -20.0);
    }

    #[test]
    fn db_maps_to_nearest_slider_position() {
        assert_eq!(db_to_slider(-40.0, -40.0, -3.0), 0);
        assert_eq!(db_to_slider(-3.0, -40.0, -3.0), 100);
        assert_eq!(db_to_slider(-20.0, -40.0, 0.0), 50);
        assert_eq!(db_to_slider(-19.9, -40.0, 0.0), 50);
        assert_eq!(db_to_slider(-19.7, -40.0, 0.0), 51);
    }

    #[test]
    fn db_outside_range_clamps() {
        assert_eq!(db_to_slider(-60.0, -40.0, -3.0), 0);
        assert_eq!(db_to_slider(10.0, -40.0, -3.0), 100);
    }

    #[test]
    fn empty_range_gives_slider_zero() {
        assert_eq!(db_to_slider(0.0, 0.0, 0.0), 0);
    }

    #[test]
    fn every_slider_position_survives_a_round_trip() {
        for pos in 0..=100 {
            assert_eq!(db_to_slider(slider_to_db(pos, -12.0, 6.8), -12.0, 6.8), pos);
        }
    }

    #[test]
    fn quadcast_endpoints_match_others_do_not() {
        assert!(is_quadcast("Microphone (HyperX QuadCast S)"));
        assert!(is_quadcast("Speakers (HyperX QuadCast S)"));
        assert!(is_quadcast("Mikrofon (2- HyperX QuadCast S)"));
        assert!(!is_quadcast("Microphone (Realtek(R) Audio)"));
        assert!(!is_quadcast("Microphone (HyperX QuadCast)"));
    }
}
