//! Output transport boundary. The simulator is the only implemented transport;
//! hardware drivers must implement the same complete-frame contract.
use crate::model::UniverseSnapshot;

pub trait DmxOutput: Send {
    /// Submit one coherent set of complete 512-slot universe frames.
    fn send_frame(&mut self, frames: &[UniverseSnapshot]) -> Result<(), &'static str>;
    fn latest_frames(&self) -> &[UniverseSnapshot];
    fn frame_count(&self) -> u64;
    fn transport_name(&self) -> &'static str;
}

#[derive(Debug, Clone, Default)]
pub struct SimulatorOutput {
    latest_frames: Vec<UniverseSnapshot>,
    frames_sent: u64,
}

impl DmxOutput for SimulatorOutput {
    fn send_frame(&mut self, frames: &[UniverseSnapshot]) -> Result<(), &'static str> {
        if frames.iter().any(|frame| frame.values.len() != 512) {
            return Err("Every DMX universe frame must contain exactly 512 slots");
        }
        self.latest_frames = frames.to_vec();
        self.frames_sent = self.frames_sent.wrapping_add(1);
        Ok(())
    }

    fn latest_frames(&self) -> &[UniverseSnapshot] {
        &self.latest_frames
    }

    fn frame_count(&self) -> u64 {
        self.frames_sent
    }

    fn transport_name(&self) -> &'static str {
        "simulator"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulator_accepts_complete_universe_frames_and_counts_them() {
        let mut output = SimulatorOutput::default();
        let frame = UniverseSnapshot { universe: 1, values: vec![42; 512] };
        output.send_frame(&[frame]).unwrap();
        assert_eq!(output.frame_count(), 1);
        assert_eq!(output.latest_frames()[0].values[0], 42);
        assert_eq!(output.transport_name(), "simulator");
    }

    #[test]
    fn simulator_rejects_partial_frames_without_replacing_last_good_frame() {
        let mut output = SimulatorOutput::default();
        let good = UniverseSnapshot { universe: 1, values: vec![90; 512] };
        output.send_frame(&[good]).unwrap();

        let partial = UniverseSnapshot { universe: 1, values: vec![1; 511] };
        assert!(output.send_frame(&[partial]).is_err());
        assert_eq!(output.frame_count(), 1);
        assert_eq!(output.latest_frames()[0].values[0], 90);
    }
}
