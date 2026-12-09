//! Pure, deterministic effect generators. Callers provide monotonic elapsed time;
//! this module never reads the wall clock and is straightforward to test.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Waveform {
    Sine,
    Triangle,
    Saw,
    Square,
    Step,
    Random,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StartEffectInput {
    pub fixture_ids: Vec<String>,
    pub attribute: String,
    pub parameters: EffectParameters,
}

#[derive(Debug, Clone, Serialize)]
pub struct EffectSummary {
    pub id: String,
    pub attribute: String,
    pub fixture_count: usize,
    pub waveform: Waveform,
    pub speed_hz: f32,
    pub size: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct EffectParameters {
    pub waveform: Waveform,
    /// Oscillations per second. Valid range: 0.01..=20.
    pub speed_hz: f32,
    /// Normalized amplitude, 0..=1.
    pub size: f32,
    /// Normalized center value, 0..=1.
    pub center: f32,
    /// Phase offset in cycles, 0..=1.
    pub phase_offset: f32,
    /// Total phase spread across the ordered fixture selection, 0..=1 cycles.
    pub phase_spread: f32,
    /// Active fraction for square waves, 0.05..=0.95.
    pub duty_cycle: f32,
    /// Stable seed for repeatable random effects.
    pub seed: u64,
}

impl EffectParameters {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !self.speed_hz.is_finite() || !(0.01..=20.0).contains(&self.speed_hz) {
            return Err("Effect speed must be between 0.01 and 20 Hz");
        }
        for (value, label) in [
            (self.size, "Effect size"),
            (self.center, "Effect center"),
            (self.phase_offset, "Effect phase"),
            (self.phase_spread, "Effect phase spread"),
        ] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(label);
            }
        }
        if !self.duty_cycle.is_finite() || !(0.05..=0.95).contains(&self.duty_cycle) {
            return Err("Square-wave duty cycle must be between 0.05 and 0.95");
        }
        Ok(())
    }
}

/// Attributes that a general-purpose effect is allowed to control. Shutter,
/// strobe and vendor/control channels are intentionally excluded.
pub fn is_safe_effect_attribute(attribute: &str) -> bool {
    matches!(
        attribute.to_ascii_lowercase().as_str(),
        "dimmer" | "intensity" | "red" | "green" | "blue" | "white" | "amber" | "uv" | "cyan" | "magenta" | "lime" | "warm_white" | "cold_white" | "pan" | "tilt"
    )
}

/// Evaluate one fixture's effect value at a supplied elapsed time.
/// Fixture order determines phase offset; elapsed time should come from a
/// monotonic clock owned by the caller.
pub fn evaluate(
    parameters: EffectParameters,
    elapsed_seconds: f64,
    fixture_index: usize,
    fixture_count: usize,
) -> Result<u8, &'static str> {
    parameters.validate()?;
    if !elapsed_seconds.is_finite() || elapsed_seconds < 0.0 {
        return Err("Elapsed effect time must be finite and non-negative");
    }
    if fixture_count == 0 || fixture_index >= fixture_count {
        return Err("Fixture index is outside the ordered target list");
    }

    let spread = if fixture_count <= 1 {
        0.0
    } else {
        parameters.phase_spread as f64 * fixture_index as f64 / (fixture_count - 1) as f64
    };
    let cycles = elapsed_seconds * parameters.speed_hz as f64
        + parameters.phase_offset as f64
        + spread;
    let phase = cycles.rem_euclid(1.0);
    let wave = match parameters.waveform {
        Waveform::Sine => ((phase * std::f64::consts::TAU).sin() + 1.0) * 0.5,
        Waveform::Triangle => 1.0 - (2.0 * phase - 1.0).abs(),
        Waveform::Saw => phase,
        Waveform::Square => if phase < parameters.duty_cycle as f64 { 1.0 } else { 0.0 },
        Waveform::Step => (phase * 8.0).floor() / 7.0,
        Waveform::Random => {
            let cycle = cycles.floor() as u64;
            let mut value = parameters.seed
                ^ cycle.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ (fixture_index as u64).wrapping_mul(0xD1B5_4A32_D192_ED03);
            value ^= value >> 30;
            value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            value ^= value >> 27;
            value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
            value ^= value >> 31;
            (value >> 11) as f64 / ((1u64 << 53) as f64)
        }
    };

    let normalized = (parameters.center as f64
        + (wave - 0.5) * 2.0 * parameters.size as f64)
        .clamp(0.0, 1.0);
    Ok((normalized * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(waveform: Waveform) -> EffectParameters {
        EffectParameters {
            waveform,
            speed_hz: 1.0,
            size: 0.5,
            center: 0.5,
            phase_offset: 0.0,
            phase_spread: 0.0,
            duty_cycle: 0.5,
            seed: 42,
        }
    }

    #[test]
    fn sine_wave_is_repeatable_and_has_expected_quarter_cycle_values() {
        let p = params(Waveform::Sine);
        assert_eq!(evaluate(p, 0.0, 0, 1), evaluate(p, 0.0, 0, 1));
        assert_eq!(evaluate(p, 0.25, 0, 1).unwrap(), 255);
        assert_eq!(evaluate(p, 0.75, 0, 1).unwrap(), 0);
    }

    #[test]
    fn square_wave_respects_duty_cycle() {
        let p = params(Waveform::Square);
        assert_eq!(evaluate(p, 0.1, 0, 1).unwrap(), 255);
        assert_eq!(evaluate(p, 0.7, 0, 1).unwrap(), 0);
    }

    #[test]
    fn phase_spread_offsets_fixtures_in_a_stable_order() {
        let mut p = params(Waveform::Saw);
        p.phase_spread = 0.5;
        let first = evaluate(p, 0.0, 0, 3).unwrap();
        let middle = evaluate(p, 0.0, 1, 3).unwrap();
        let last = evaluate(p, 0.0, 2, 3).unwrap();
        assert!(first < middle && middle < last);
    }

    #[test]
    fn random_waveform_is_deterministic_for_seed_cycle_and_fixture() {
        let p = params(Waveform::Random);
        assert_eq!(evaluate(p, 3.2, 1, 4), evaluate(p, 3.2, 1, 4));
        assert_ne!(evaluate(p, 3.2, 1, 4), evaluate(p, 3.2, 2, 4));
    }

    #[test]
    fn output_is_clamped_and_invalid_parameters_are_rejected() {
        let mut p = params(Waveform::Triangle);
        p.center = 0.0;
        p.size = 1.0;
        assert_eq!(evaluate(p, 0.25, 0, 1).unwrap(), 0);
        p.speed_hz = f32::NAN;
        assert!(evaluate(p, 0.25, 0, 1).is_err());
    }

    #[test]
    fn generic_effects_cannot_target_shutter_or_control_channels() {
        assert!(is_safe_effect_attribute("dimmer"));
        assert!(is_safe_effect_attribute("pan"));
        assert!(!is_safe_effect_attribute("shutter"));
        assert!(!is_safe_effect_attribute("other"));
    }
}
