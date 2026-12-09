//! Deterministic attribute-layer resolution for live busking.
//!
//! This module is deliberately independent of the API, database and wall clock.
//! The real-time engine can feed it programmer, playback, preset-fader and effect
//! contributions and test the result without requiring DMX hardware.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeBehavior {
    /// Highest value wins among equal-priority replacement layers (typical dimmers).
    HighestTakesPrecedence,
    /// Most recently activated replacement wins among equal-priority layers.
    LatestTakesPrecedence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendMode {
    /// Replace the value selected by the attribute's HTP/LTP policy.
    Replace,
    /// Add a signed offset, then clamp to the DMX range.
    Add,
    /// Multiply the current value by value / 255 (255 means 100%).
    Multiply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerSource {
    Programmer,
    Playback,
    PresetFader,
    Effect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contribution {
    pub source: LayerSource,
    /// Higher priority layers suppress lower priority layers.
    pub priority: u8,
    /// Monotonically increasing activation counter; used for LTP and modifier order.
    pub activation_order: u64,
    pub blend: BlendMode,
    /// Replace/Multiply: 0..=255. Add: -255..=255.
    pub value: i16,
}

impl Contribution {
    pub fn validate(&self) -> Result<(), &'static str> {
        let valid = match self.blend {
            BlendMode::Replace | BlendMode::Multiply => (0..=255).contains(&self.value),
            BlendMode::Add => (-255..=255).contains(&self.value),
        };
        if valid { Ok(()) } else { Err("Contribution value is outside the valid range for its blend mode") }
    }
}

/// Default policy until a fixture profile supplies explicit attribute semantics.
/// Intensity is HTP; color, position and discrete attributes are LTP.
pub fn default_behavior(attribute: &str) -> AttributeBehavior {
    match attribute.to_ascii_lowercase().as_str() {
        "dimmer" | "intensity" => AttributeBehavior::HighestTakesPrecedence,
        _ => AttributeBehavior::LatestTakesPrecedence,
    }
}

/// Resolve contributions for exactly one fixture attribute.
///
/// Only the highest active priority participates. At that priority, replacement
/// layers use the attribute's HTP/LTP rule. Additive and multiplicative layers
/// are then applied in activation order. An empty slice means "no layer owns
/// this attribute" and returns None, allowing the underlying playback to show.
pub fn resolve_attribute(
    contributions: &[Contribution],
    behavior: AttributeBehavior,
) -> Option<u8> {
    let valid: Vec<&Contribution> = contributions.iter()
        .filter(|layer| layer.validate().is_ok())
        .collect();
    if valid.is_empty() {
        return None;
    }

    // First choose the winning replacement. Relative effects can then modify
    // that base only when their priority is at least as high as its owner.
    let replacement_priority = valid.iter()
        .filter(|layer| layer.blend == BlendMode::Replace)
        .map(|layer| layer.priority)
        .max();

    let (mut value, modifier_floor) = if let Some(priority) = replacement_priority {
        let replacements = valid.iter().copied()
            .filter(|layer| layer.blend == BlendMode::Replace && layer.priority == priority);
        let winner = match behavior {
            AttributeBehavior::HighestTakesPrecedence => replacements
                .max_by(|a, b| a.value.cmp(&b.value).then(a.activation_order.cmp(&b.activation_order))),
            AttributeBehavior::LatestTakesPrecedence => replacements
                .max_by_key(|layer| layer.activation_order),
        }?;
        (winner.value as i32, priority)
    } else {
        // A modifier-only attribute is still a valid live contribution. Use
        // only the highest-priority modifier tier as its starting ownership.
        let priority = valid.iter().map(|layer| layer.priority).max()?;
        (0, priority)
    };

    let mut modifiers: Vec<&Contribution> = valid.into_iter()
        .filter(|layer| layer.blend != BlendMode::Replace && layer.priority >= modifier_floor)
        .collect();
    modifiers.sort_by_key(|layer| layer.activation_order);

    for layer in modifiers {
        value = match layer.blend {
            BlendMode::Replace => value,
            BlendMode::Add => value + layer.value as i32,
            BlendMode::Multiply => (value * layer.value as i32 + 127) / 255,
        };
        value = value.clamp(0, 255);
    }

    Some(value as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(source: LayerSource, priority: u8, order: u64, blend: BlendMode, value: i16) -> Contribution {
        Contribution { source, priority, activation_order: order, blend, value }
    }

    #[test]
    fn higher_priority_programmer_overrides_running_playback() {
        let contributions = vec![
            layer(LayerSource::Playback, 30, 1, BlendMode::Replace, 90),
            layer(LayerSource::Programmer, 100, 2, BlendMode::Replace, 210),
        ];
        assert_eq!(
            resolve_attribute(&contributions, AttributeBehavior::LatestTakesPrecedence),
            Some(210)
        );
    }

    #[test]
    fn intensity_uses_htp_at_equal_priority() {
        let contributions = vec![
            layer(LayerSource::Playback, 30, 1, BlendMode::Replace, 120),
            layer(LayerSource::PresetFader, 30, 2, BlendMode::Replace, 190),
        ];
        assert_eq!(
            resolve_attribute(&contributions, AttributeBehavior::HighestTakesPrecedence),
            Some(190)
        );
    }

    #[test]
    fn color_and_position_can_use_ltp_at_equal_priority() {
        let contributions = vec![
            layer(LayerSource::Playback, 30, 8, BlendMode::Replace, 40),
            layer(LayerSource::Programmer, 30, 9, BlendMode::Replace, 170),
        ];
        assert_eq!(
            resolve_attribute(&contributions, AttributeBehavior::LatestTakesPrecedence),
            Some(170)
        );
    }

    #[test]
    fn lower_priority_effect_cannot_modify_higher_priority_programmer() {
        let contributions = vec![
            layer(LayerSource::Effect, 20, 2, BlendMode::Add, 80),
            layer(LayerSource::Programmer, 100, 1, BlendMode::Replace, 100),
        ];
        assert_eq!(
            resolve_attribute(&contributions, AttributeBehavior::HighestTakesPrecedence),
            Some(100)
        );
    }

    #[test]
    fn additive_effect_is_clamped_to_dmx_range() {
        let contributions = vec![
            layer(LayerSource::Playback, 30, 1, BlendMode::Replace, 230),
            layer(LayerSource::Effect, 30, 2, BlendMode::Add, 60),
        ];
        assert_eq!(
            resolve_attribute(&contributions, AttributeBehavior::HighestTakesPrecedence),
            Some(255)
        );
    }

    #[test]
    fn multiplicative_effect_scales_the_selected_value() {
        let contributions = vec![
            layer(LayerSource::Playback, 30, 1, BlendMode::Replace, 200),
            layer(LayerSource::Effect, 30, 2, BlendMode::Multiply, 128),
        ];
        assert_eq!(
            resolve_attribute(&contributions, AttributeBehavior::HighestTakesPrecedence),
            Some(100)
        );
    }

    #[test]
    fn higher_priority_effect_can_modify_a_lower_priority_playback() {
        let contributions = vec![
            layer(LayerSource::Playback, 30, 1, BlendMode::Replace, 100),
            layer(LayerSource::Effect, 50, 2, BlendMode::Add, 40),
        ];
        assert_eq!(
            resolve_attribute(&contributions, AttributeBehavior::HighestTakesPrecedence),
            Some(140)
        );
    }

    #[test]
    fn no_contributions_leaves_the_attribute_unowned() {
        assert_eq!(resolve_attribute(&[], AttributeBehavior::LatestTakesPrecedence), None);
    }

    #[test]
    fn invalid_layer_values_are_not_applied() {
        let contributions = vec![
            layer(LayerSource::Playback, 30, 1, BlendMode::Replace, 300),
            layer(LayerSource::Programmer, 20, 2, BlendMode::Replace, 80),
        ];
        assert_eq!(
            resolve_attribute(&contributions, AttributeBehavior::LatestTakesPrecedence),
            Some(80)
        );
        assert!(contributions[0].validate().is_err());
    }
}
