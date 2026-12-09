use crate::model::{Fixture, UniverseSnapshot};
use std::collections::{BTreeMap, HashMap};

fn is_intensity_attribute(attribute: &str) -> bool {
    matches!(attribute, "dimmer" | "intensity")
}

fn is_emitter_attribute(attribute: &str) -> bool {
    matches!(attribute, "red" | "green" | "blue" | "white" | "amber" | "uv" | "cyan" | "magenta" | "lime" | "warm_white" | "cold_white")
}

pub fn snapshots(fixtures: &HashMap<String, Fixture>, master: f32, blackout: bool) -> Vec<UniverseSnapshot> {
    let mut universes: BTreeMap<u16, Vec<u8>> = BTreeMap::new();
    let master = if master.is_finite() { master.clamp(0.0, 1.0) } else { 0.0 };
    for fixture in fixtures.values() {
        let buffer = universes.entry(fixture.universe).or_insert_with(|| vec![0; 512]);
        let has_intensity_channel = fixture.channels.iter()
            .any(|channel| is_intensity_attribute(&channel.attribute));
        for (index, channel) in fixture.channels.iter().enumerate() {
            let slot = fixture.address - 1 + index;
            if slot >= 512 { continue; }

            // If a fixture has a dedicated intensity master, the console master
            // acts there only. Scaling both dimmer and RGB would multiply the
            // master twice on fixtures that internally multiply those channels.
            // RGB-only fixtures have no intensity channel, so their emitters
            // receive the master directly.
            let master_target = if has_intensity_channel {
                is_intensity_attribute(&channel.attribute)
            } else {
                is_emitter_attribute(&channel.attribute)
            };
            let value = if blackout && master_target {
                0
            } else if master_target {
                (channel.value as f32 * master).round() as u8
            } else {
                channel.value
            };
            buffer[slot] = value;
        }
    }
    universes.into_iter().map(|(universe, values)| UniverseSnapshot { universe, values }).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Fixture, FixtureChannel};

    #[test]
    fn builds_a_512_slot_universe_with_one_based_addresses_and_master() {
        let fixture = Fixture {
            id: "f1".into(), name: "PAR".into(), universe: 1, address: 1,
            channels: vec![FixtureChannel { name: "Dimmer".into(), attribute: "dimmer".into(), value: 200 }],
        };
        let fixtures = HashMap::from([("f1".into(), fixture)]);
        let result = snapshots(&fixtures, 0.5, false);
        assert_eq!(result[0].values.len(), 512);
        assert_eq!(result[0].values[0], 100);
        assert_eq!(result[0].values[1], 0);
    }

    #[test]
    fn grand_master_scales_rgb_channels_without_affecting_pan_or_shutter() {
        let fixture = Fixture {
            id: "rgb".into(), name: "RGB PAR".into(), universe: 1, address: 1,
            channels: vec![
                FixtureChannel { name: "Red".into(), attribute: "red".into(), value: 200 },
                FixtureChannel { name: "Pan".into(), attribute: "pan".into(), value: 90 },
                FixtureChannel { name: "Shutter".into(), attribute: "shutter".into(), value: 255 },
            ],
        };
        let fixtures = HashMap::from([("rgb".into(), fixture)]);
        let values = &snapshots(&fixtures, 0.5, false)[0].values;
        assert_eq!(values[0], 100);
        assert_eq!(values[1], 90);
        assert_eq!(values[2], 255);
    }

    #[test]
    fn blackout_zeroes_light_output_without_resetting_movement_or_controls() {
        let fixture = Fixture {
            id: "f1".into(), name: "Moving head".into(), universe: 1, address: 10,
            channels: vec![
                FixtureChannel { name: "Pan".into(), attribute: "pan".into(), value: 120 },
                FixtureChannel { name: "Dimmer".into(), attribute: "dimmer".into(), value: 255 },
                FixtureChannel { name: "Blue".into(), attribute: "blue".into(), value: 180 },
            ],
        };
        let fixtures = HashMap::from([("f1".into(), fixture)]);
        let values = &snapshots(&fixtures, 1.0, true)[0].values;
        assert_eq!(values[9], 120);
        assert_eq!(values[10], 0);
        assert_eq!(values[11], 180);
    }

    #[test]
    fn grand_master_scales_only_dimmer_when_fixture_has_dedicated_intensity() {
        let fixture = Fixture {
            id: "rgb-dimmer".into(), name: "RGB PAR with dimmer".into(),
            universe: 1, address: 1,
            channels: vec![
                FixtureChannel { name: "Dimmer".into(), attribute: "dimmer".into(), value: 200 },
                FixtureChannel { name: "Red".into(), attribute: "red".into(), value: 180 },
                FixtureChannel { name: "Green".into(), attribute: "green".into(), value: 120 },
            ],
        };
        let fixtures = HashMap::from([("rgb-dimmer".into(), fixture)]);
        let values = &snapshots(&fixtures, 0.5, false)[0].values;
        assert_eq!(values[0], 100);
        assert_eq!(values[1], 180);
        assert_eq!(values[2], 120);
    }

    #[test]
    fn blackout_only_zeros_dimmer_when_fixture_has_dedicated_intensity() {
        let fixture = Fixture {
            id: "rgb-dimmer".into(), name: "RGB PAR with dimmer".into(),
            universe: 1, address: 1,
            channels: vec![
                FixtureChannel { name: "Dimmer".into(), attribute: "dimmer".into(), value: 200 },
                FixtureChannel { name: "Red".into(), attribute: "red".into(), value: 180 },
            ],
        };
        let fixtures = HashMap::from([("rgb-dimmer".into(), fixture)]);
        let values = &snapshots(&fixtures, 1.0, true)[0].values;
        assert_eq!(values[0], 0);
        assert_eq!(values[1], 180);
    }
}

pub fn transition_channel(attribute: &str, from: u8, to: u8, progress: f32, final_step: bool) -> u8 {
    let continuous = matches!(attribute, "dimmer" | "intensity" | "red" | "green" | "blue" | "white" | "amber" | "uv" | "cyan" | "magenta" | "lime" | "warm_white" | "cold_white" | "pan" | "pan_fine" | "tilt" | "tilt_fine");
    if continuous {
        (from as f32 + (to as f32 - from as f32) * progress.clamp(0.0, 1.0)).round() as u8
    } else if final_step {
        to
    } else {
        from
    }
}

#[cfg(test)]
mod transition_tests {
    use super::transition_channel;

    #[test]
    fn dimmer_interpolates_during_a_fade() {
        assert_eq!(transition_channel("dimmer", 0, 200, 0.5, false), 100);
    }

    #[test]
    fn discrete_shutter_does_not_pass_through_undefined_values() {
        assert_eq!(transition_channel("shutter", 0, 255, 0.5, false), 0);
        assert_eq!(transition_channel("shutter", 0, 255, 1.0, true), 255);
    }
}
