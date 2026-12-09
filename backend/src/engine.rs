use crate::model::{Fixture, UniverseSnapshot};
use std::collections::{BTreeMap, HashMap};

pub fn snapshots(fixtures: &HashMap<String, Fixture>, master: f32, blackout: bool) -> Vec<UniverseSnapshot> {
    let mut universes: BTreeMap<u16, Vec<u8>> = BTreeMap::new();
    for fixture in fixtures.values() {
        let buffer = universes.entry(fixture.universe).or_insert_with(|| vec![0; 512]);
        for (index, channel) in fixture.channels.iter().enumerate() {
            let slot = fixture.address - 1 + index;
            if slot < 512 {
                // Blackout affects intensity only. Pan, tilt, color and other attributes
                // remain where they are, avoiding unintended fixture movement/reset.
                let value = if channel.attribute == "dimmer" {
                    if blackout { 0 } else { (channel.value as f32 * master).round() as u8 }
                } else {
                    channel.value
                };
                buffer[slot] = value;
            }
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
    fn blackout_zeroes_intensity_without_resetting_other_attributes() {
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
}
