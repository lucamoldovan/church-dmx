//! Deterministic attribute-layer resolution for live busking.
//!
//! This module is deliberately independent of the API, database and wall clock.
//! The real-time engine can feed it programmer, playback, preset-fader and effect
//! contributions and test the result without requiring DMX hardware.

use std::collections::HashMap;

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
/// The highest-priority replacement establishes the base using the attribute's
/// HTP/LTP rule. Additive and multiplicative layers at that priority or higher
/// are applied in activation order. An empty slice returns None, allowing the
/// underlying playback to show.
pub fn resolve_attribute(
    contributions: &[Contribution],
    behavior: AttributeBehavior,
) -> Option<u8> {
    resolve_contributions(contributions.iter(), behavior)
}

fn resolve_contributions<'a>(
    contributions: impl IntoIterator<Item = &'a Contribution>,
    behavior: AttributeBehavior,
) -> Option<u8> {
    let valid: Vec<&Contribution> = contributions.into_iter()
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


/// Stable key for one semantic fixture attribute. A fixture's "red" and
/// "dimmer" are separate ownership lanes even when they share one DMX device.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AttributeKey {
    pub fixture_id: String,
    pub attribute: String,
}

impl AttributeKey {
    pub fn new(fixture_id: impl Into<String>, attribute: impl Into<String>) -> Self {
        Self { fixture_id: fixture_id.into(), attribute: attribute.into() }
    }
}

#[derive(Debug, Clone)]
struct OwnedLayer {
    owner_id: String,
    contribution: Contribution,
}

/// In-memory ownership store for live busking layers.
///
/// An owner is typically a programmer session, playback instance, preset fader
/// or effect instance. Updating an owner replaces its contribution for that
/// attribute; clearing/releasing an owner removes only its own contributions.
#[derive(Debug, Default, Clone)]
pub struct LayerStore {
    by_attribute: HashMap<AttributeKey, Vec<OwnedLayer>>,
    /// Per-owner playback levels are applied to each owner's contribution
    /// before HTP/LTP resolution. This is essential: scaling the merged
    /// attribute would incorrectly let one executor's fader affect another.
    owner_levels: HashMap<String, u8>,
    /// Whether a fixture has a dedicated intensity channel. RGB-only fixtures
    /// use their emitter channels as the executor-fader target instead.
    fixture_has_intensity: HashMap<String, bool>,
}

impl LayerStore {
    pub fn set_fixture_intensity_capability(&mut self, fixture_id: impl Into<String>, has_intensity: bool) {
        self.fixture_has_intensity.insert(fixture_id.into(), has_intensity);
    }

    pub fn upsert(
        &mut self,
        key: AttributeKey,
        owner_id: impl Into<String>,
        contribution: Contribution,
    ) -> Result<(), &'static str> {
        contribution.validate()?;
        let owner_id = owner_id.into();
        let layers = self.by_attribute.entry(key).or_default();
        if let Some(existing) = layers.iter_mut().find(|layer| layer.owner_id == owner_id) {
            existing.contribution = contribution;
        } else {
            layers.push(OwnedLayer { owner_id, contribution });
        }
        Ok(())
    }

    /// Remove every live layer belonging to a fixture being unpatched.
    pub fn remove_fixture(&mut self, fixture_id: &str) -> usize {
        let mut removed = 0;
        self.by_attribute.retain(|key, layers| {
            if key.fixture_id == fixture_id {
                removed += layers.len();
                false
            } else {
                !layers.is_empty()
            }
        });
        self.fixture_has_intensity.remove(fixture_id);
        removed
    }

    /// Remove one owner's values from every fixture attribute it controls.
    /// Returns the number of attribute contributions removed.
    pub fn remove_owner(&mut self, owner_id: &str) -> usize {
        let mut removed = 0;
        self.by_attribute.retain(|_, layers| {
            let before = layers.len();
            layers.retain(|layer| layer.owner_id != owner_id);
            removed += before - layers.len();
            !layers.is_empty()
        });
        removed
    }

    /// Set an independent 0..=255 fader for one playback owner. The value is
    /// applied to that owner's layer before HTP/LTP selection, so lowering one
    /// executor cannot attenuate an unrelated executor on the same attribute.
    pub fn set_owner_level(&mut self, owner_id: impl Into<String>, level: u8) {
        self.owner_levels.insert(owner_id.into(), level);
    }

    pub fn owner_level(&self, owner_id: &str) -> u8 {
        self.owner_levels.get(owner_id).copied().unwrap_or(255)
    }

    pub fn clear_owner_level(&mut self, owner_id: &str) {
        self.owner_levels.remove(owner_id);
    }

    /// Remove one owner's value from one fixture attribute only.
    pub fn remove_attribute_owner(&mut self, key: &AttributeKey, owner_id: &str) -> bool {
        let (removed, empty) = if let Some(layers) = self.by_attribute.get_mut(key) {
            let before = layers.len();
            layers.retain(|layer| layer.owner_id != owner_id);
            (layers.len() != before, layers.is_empty())
        } else {
            (false, false)
        };
        if empty {
            self.by_attribute.remove(key);
        }
        removed
    }

    pub fn resolve(&self, key: &AttributeKey, behavior: AttributeBehavior) -> Option<u8> {
        let layers = self.by_attribute.get(key)?;
        // Scale each owner's replacement contribution before arbitration.
        // Applying a fader after HTP would incorrectly scale competing playbacks.
        let adjusted = layers.iter().map(|layer| {
            let mut contribution = layer.contribution.clone();
            let is_intensity = matches!(key.attribute.as_str(), "dimmer" | "intensity");
            let is_rgb_emitter = matches!(key.attribute.as_str(), "red" | "green" | "blue" | "white" | "amber" | "uv" | "cyan" | "magenta" | "lime" | "warm_white" | "cold_white");
            let rgb_only_fixture = !self.fixture_has_intensity.get(&key.fixture_id).copied().unwrap_or(false);
            if contribution.blend == BlendMode::Replace && (is_intensity || (rgb_only_fixture && is_rgb_emitter)) {
                let level = self.owner_level(&layer.owner_id) as i32;
                contribution.value = ((contribution.value as i32 * level + 127) / 255) as i16;
            }
            contribution
        }).collect::<Vec<_>>();
        resolve_contributions(adjusted.iter(), behavior)
    }

    pub fn layer_count(&self, key: &AttributeKey) -> usize {
        self.by_attribute.get(key).map_or(0, Vec::len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(source: LayerSource, priority: u8, order: u64, blend: BlendMode, value: i16) -> Contribution {
        Contribution { source, priority, activation_order: order, blend, value }
    }

    #[test]
    fn independent_owner_faders_scale_before_htp_arbitration() {
        let mut store = LayerStore::default();
        let key = AttributeKey::new("front", "dimmer");
        store.upsert(key.clone(), "executor:101", layer(LayerSource::Playback, 30, 1, BlendMode::Replace, 200)).unwrap();
        store.upsert(key.clone(), "executor:102", layer(LayerSource::Playback, 30, 2, BlendMode::Replace, 150)).unwrap();

        store.set_owner_level("executor:101", 128);
        store.set_owner_level("executor:102", 255);

        // Executor 101 is attenuated to ~100 before HTP, so executor 102 wins.
        assert_eq!(store.resolve(&key, AttributeBehavior::HighestTakesPrecedence), Some(150));
        store.set_owner_level("executor:102", 64);
        assert_eq!(store.resolve(&key, AttributeBehavior::HighestTakesPrecedence), Some(100));
    }

    #[test]
    fn momentary_flash_owner_overrides_then_releases_to_sequence_playback() {
        let mut store = LayerStore::default();
        let key = AttributeKey::new("front", "dimmer");
        store.upsert(key.clone(), "playback:sequence:sunday", layer(LayerSource::Playback, 30, 1, BlendMode::Replace, 120)).unwrap();
        store.upsert(key.clone(), "playback:flash:sunday", layer(LayerSource::Playback, 40, 2, BlendMode::Replace, 255)).unwrap();
        assert_eq!(store.resolve(&key, AttributeBehavior::HighestTakesPrecedence), Some(255));
        store.remove_owner("playback:flash:sunday");
        assert_eq!(store.resolve(&key, AttributeBehavior::HighestTakesPrecedence), Some(120));
    }

    #[test]
    fn executor_fader_never_scales_pan_or_tilt() {
        let mut store = LayerStore::default();
        store.set_fixture_intensity_capability("moving", true);
        let pan = AttributeKey::new("moving", "pan");
        let dimmer = AttributeKey::new("moving", "dimmer");
        store.upsert(pan.clone(), "playback", layer(LayerSource::Playback, 30, 1, BlendMode::Replace, 200)).unwrap();
        store.upsert(dimmer.clone(), "playback", layer(LayerSource::Playback, 30, 1, BlendMode::Replace, 200)).unwrap();
        store.set_owner_level("playback", 128);
        assert_eq!(store.resolve(&pan, AttributeBehavior::LatestTakesPrecedence), Some(200));
        assert_eq!(store.resolve(&dimmer, AttributeBehavior::HighestTakesPrecedence), Some(100));
    }

    #[test]
    fn executor_fader_scales_rgb_only_fixtures_without_touching_discrete_channels() {
        let mut store = LayerStore::default();
        store.set_fixture_intensity_capability("rgb", false);
        let red = AttributeKey::new("rgb", "red");
        let shutter = AttributeKey::new("rgb", "shutter");
        store.upsert(red.clone(), "playback", layer(LayerSource::Playback, 30, 1, BlendMode::Replace, 200)).unwrap();
        store.upsert(shutter.clone(), "playback", layer(LayerSource::Playback, 30, 1, BlendMode::Replace, 255)).unwrap();
        store.set_owner_level("playback", 128);
        assert_eq!(store.resolve(&red, AttributeBehavior::LatestTakesPrecedence), Some(100));
        assert_eq!(store.resolve(&shutter, AttributeBehavior::LatestTakesPrecedence), Some(255));
    }

    #[test]
    fn stopping_an_owner_keeps_its_fader_setting_for_the_next_go() {
        let mut store = LayerStore::default();
        let key = AttributeKey::new("front", "dimmer");
        store.upsert(key.clone(), "executor:101", layer(LayerSource::Playback, 30, 1, BlendMode::Replace, 200)).unwrap();
        store.set_owner_level("executor:101", 64);
        assert_eq!(store.resolve(&key, AttributeBehavior::HighestTakesPrecedence), Some(50));
        store.remove_owner("executor:101");
        assert_eq!(store.owner_level("executor:101"), 64);
        store.clear_owner_level("executor:101");
        assert_eq!(store.owner_level("executor:101"), 255);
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
    fn clearing_programmer_reveals_the_still_running_playback() {
        let key = AttributeKey::new("spot-1", "color");
        let mut store = LayerStore::default();
        store.upsert(key.clone(), "playback:verse", layer(
            LayerSource::Playback, 30, 1, BlendMode::Replace, 80
        )).unwrap();
        store.upsert(key.clone(), "programmer", layer(
            LayerSource::Programmer, 100, 2, BlendMode::Replace, 210
        )).unwrap();

        assert_eq!(store.resolve(&key, AttributeBehavior::LatestTakesPrecedence), Some(210));
        assert_eq!(store.remove_owner("programmer"), 1);
        assert_eq!(store.resolve(&key, AttributeBehavior::LatestTakesPrecedence), Some(80));
    }

    #[test]
    fn releasing_one_effect_preserves_other_live_owners() {
        let key = AttributeKey::new("wash-1", "dimmer");
        let mut store = LayerStore::default();
        store.upsert(key.clone(), "playback:chorus", layer(
            LayerSource::Playback, 30, 1, BlendMode::Replace, 120
        )).unwrap();
        store.upsert(key.clone(), "effect:wave", layer(
            LayerSource::Effect, 40, 2, BlendMode::Add, 35
        )).unwrap();
        store.upsert(key.clone(), "programmer", layer(
            LayerSource::Programmer, 100, 3, BlendMode::Replace, 200
        )).unwrap();

        assert_eq!(store.remove_owner("effect:wave"), 1);
        assert_eq!(store.layer_count(&key), 2);
        assert_eq!(store.resolve(&key, AttributeBehavior::HighestTakesPrecedence), Some(200));
    }

    #[test]
    fn owner_updates_replace_existing_layer_instead_of_duplicating_it() {
        let key = AttributeKey::new("wash-2", "dimmer");
        let mut store = LayerStore::default();
        store.upsert(key.clone(), "fader:front-wash", layer(
            LayerSource::PresetFader, 40, 1, BlendMode::Replace, 100
        )).unwrap();
        store.upsert(key.clone(), "fader:front-wash", layer(
            LayerSource::PresetFader, 40, 2, BlendMode::Replace, 175
        )).unwrap();

        assert_eq!(store.layer_count(&key), 1);
        assert_eq!(store.resolve(&key, AttributeBehavior::HighestTakesPrecedence), Some(175));
    }

    #[test]
    fn attribute_clear_does_not_clear_other_attributes_from_same_owner() {
        let dimmer = AttributeKey::new("wash-3", "dimmer");
        let red = AttributeKey::new("wash-3", "red");
        let mut store = LayerStore::default();
        for key in [&dimmer, &red] {
            store.upsert(key.clone(), "programmer", layer(
                LayerSource::Programmer, 100, 1, BlendMode::Replace, 180
            )).unwrap();
        }

        assert!(store.remove_attribute_owner(&red, "programmer"));
        assert_eq!(store.resolve(&dimmer, AttributeBehavior::HighestTakesPrecedence), Some(180));
        assert_eq!(store.resolve(&red, AttributeBehavior::LatestTakesPrecedence), None);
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


#[cfg(test)]
mod fixture_release_tests {
    use super::*;

    #[test]
    fn removing_fixture_releases_all_of_its_layers_only() {
        let mut store = LayerStore::default();
        let front = AttributeKey::new("front-wash", "dimmer");
        let rear = AttributeKey::new("rear-wash", "dimmer");
        let value = Contribution {
            source: LayerSource::Playback,
            priority: 30,
            activation_order: 1,
            blend: BlendMode::Replace,
            value: 180,
        };
        store.upsert(front.clone(), "playback:scene", value.clone()).unwrap();
        store.upsert(rear.clone(), "playback:scene", value).unwrap();

        assert_eq!(store.remove_fixture("front-wash"), 1);
        assert_eq!(store.resolve(&front, default_behavior("dimmer")), None);
        assert_eq!(store.resolve(&rear, default_behavior("dimmer")), Some(180));
    }

    #[test]
    fn defaults_use_htp_for_intensity_and_ltp_for_other_attributes() {
        assert_eq!(default_behavior("dimmer"), AttributeBehavior::HighestTakesPrecedence);
        assert_eq!(default_behavior("intensity"), AttributeBehavior::HighestTakesPrecedence);
        assert_eq!(default_behavior("red"), AttributeBehavior::LatestTakesPrecedence);
        assert_eq!(default_behavior("pan"), AttributeBehavior::LatestTakesPrecedence);
    }
}
