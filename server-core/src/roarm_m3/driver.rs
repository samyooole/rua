//! RUA plant adapter for the RoArm-M3 serial driver.

use std::time::{Duration, Instant};

use anyhow::{Context, anyhow};
use hebbian_roarm_m3::{FeedbackResponse, RoArmM3, RoArmM3Config, SerialTransport, WorkerError};

use crate::guard::GuardedArm;
use crate::plant::{CommunicationFailure, Feedback, Plant, PlantWritePermit, RecoveryObservation};
use crate::roarm_m3::RoArmM3Settings;

const VELOCITY_TIME_CONSTANT_SECONDS: f64 = 0.04;
const FIRST_STATE_TIMEOUT_SECONDS: f64 = 3.0;

/// RUA's hardware view of one RoArm-M3.
pub struct RoArmM3Plant {
    driver: RoArmM3,
    config: RoArmM3Config,
    enable_drift_limit_radians: f64,
    velocities: [f64; 5],
    last_positions: Option<[f64; 5]>,
    last_time: Option<Instant>,
    gripper_target_firmware: f64,
}

impl RoArmM3Plant {
    /// Open the serial port and wait for the first valid state.
    ///
    /// # Errors
    /// The settings are invalid, the port cannot be opened, the worker cannot
    /// start, or no valid state arrives within the timeout.
    pub fn open(
        settings: &RoArmM3Settings,
        enable_drift_limit_radians: f64,
    ) -> anyhow::Result<Self> {
        let config = settings.runtime_config()?;
        let transport = SerialTransport::open(&config.port, config.baud_rate, config.read_timeout)
            .context("Cannot open the RoArm-M3 serial port")?;
        let driver = RoArmM3::open(config.clone(), transport)?;
        let deadline = Instant::now() + Duration::from_secs_f64(FIRST_STATE_TIMEOUT_SECONDS);
        let first = loop {
            match driver.read_feedback() {
                Ok(feedback) => break feedback,
                Err(WorkerError::NoState | WorkerError::StaleState { .. })
                    if Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => return Err(worker_error(error)),
            }
        };
        let gripper_target_firmware = first.gripper;
        Ok(Self {
            driver,
            config,
            enable_drift_limit_radians,
            velocities: [0.0; 5],
            last_positions: None,
            last_time: None,
            gripper_target_firmware,
        })
    }

    fn mapped_feedback(&mut self, raw: &FeedbackResponse) -> Feedback {
        let positions = self.mapped_positions(raw);
        self.update_velocities(positions);
        let voltage_volts = raw.voltage_volts();
        let fault = if voltage_volts < self.config.min_voltage_volts
            || voltage_volts > self.config.max_voltage_volts
        {
            Some(format!(
                "RoArm-M3 voltage {voltage_volts:.2} V is outside {:.2}..{:.2} V",
                self.config.min_voltage_volts, self.config.max_voltage_volts
            ))
        } else {
            None
        };
        Feedback {
            positions: positions.to_vec(),
            velocities: self.velocities.to_vec(),
            efforts: raw.arm_loads().to_vec(),
            temperatures_celsius: Vec::new(),
            voltages_volts: vec![voltage_volts],
            environment_confirmations: Vec::new(),
            gripper_angle: Some(self.config.gripper.to_urdf(raw.gripper)),
            fault,
        }
    }

    fn mapped_positions(&self, raw: &FeedbackResponse) -> [f64; 5] {
        let firmware = raw.arm_joints();
        std::array::from_fn(|index| self.config.joints[index].to_urdf(firmware[index]))
    }

    fn update_velocities(&mut self, positions: [f64; 5]) {
        let now = Instant::now();
        if let (Some(previous), Some(previous_time)) = (self.last_positions, self.last_time) {
            let seconds = now.duration_since(previous_time).as_secs_f64();
            if seconds > 0.0 && seconds <= 0.5 {
                let blend = seconds / (VELOCITY_TIME_CONSTANT_SECONDS + seconds);
                for ((velocity, position), previous) in
                    self.velocities.iter_mut().zip(positions).zip(previous)
                {
                    *velocity += blend * ((position - previous) / seconds - *velocity);
                }
            } else {
                self.velocities = [0.0; 5];
            }
        }
        self.last_positions = Some(positions);
        self.last_time = Some(now);
    }

    fn gripper_firmware(&self, urdf_radians: f64) -> f64 {
        self.config.gripper.to_firmware(urdf_radians)
    }

    /// Turn torque off and confirm it. This is for maintenance commands that
    /// have no controller write permit.
    ///
    /// # Errors
    /// The release command fails or the arm does not confirm torque off.
    pub fn release_now(&mut self) -> anyhow::Result<()> {
        self.driver.release()?;
        Ok(())
    }
}

impl Plant for RoArmM3Plant {
    fn read_feedback_into(&mut self, feedback: &mut Feedback) -> anyhow::Result<()> {
        let raw = self.driver.read_feedback().map_err(worker_error)?;
        *feedback = self.mapped_feedback(&raw);
        Ok(())
    }

    fn command(
        &mut self,
        _permit: &PlantWritePermit,
        positions: &[f64],
        _seconds: f64,
    ) -> anyhow::Result<()> {
        let positions: [f64; 5] = positions
            .try_into()
            .map_err(|_| anyhow!("The RoArm-M3 command needs five arm joints"))?;
        let mut firmware = [0.0; 6];
        for (index, position) in positions.iter().enumerate() {
            firmware[index] = self.config.joints[index].to_firmware(*position);
        }
        firmware[5] = self.gripper_target_firmware;
        self.driver
            .command_joints(firmware, 0.0, 10)
            .map_err(worker_error)
    }

    fn command_gripper(&mut self, _permit: &PlantWritePermit, angle: f64) -> anyhow::Result<()> {
        let firmware = self.gripper_firmware(angle);
        self.driver
            .command_gripper(firmware, 0.0, 10)
            .map_err(worker_error)?;
        self.gripper_target_firmware = firmware;
        Ok(())
    }

    fn preflight(&mut self) -> anyhow::Result<()> {
        self.driver.preflight()?;
        Ok(())
    }

    fn enable(&mut self, _permit: &PlantWritePermit) -> anyhow::Result<()> {
        self.driver.enable(self.enable_drift_limit_radians)?;
        Ok(())
    }

    fn release(&mut self, _permit: &PlantWritePermit) -> anyhow::Result<()> {
        self.driver.release()?;
        Ok(())
    }

    fn observe_recovery(&mut self) -> anyhow::Result<RecoveryObservation> {
        let raw = self.driver.read_feedback().map_err(worker_error)?;
        Ok(self.recovery_observation(&raw))
    }

    fn hold_recovery(&mut self, _permit: &PlantWritePermit) -> anyhow::Result<RecoveryObservation> {
        self.driver.enable(self.enable_drift_limit_radians)?;
        let raw = self.driver.read_feedback().map_err(worker_error)?;
        Ok(self.recovery_observation(&raw))
    }

    fn enable_recovery(
        &mut self,
        _permit: &PlantWritePermit,
        drift_limit_radians: f64,
    ) -> anyhow::Result<RecoveryObservation> {
        self.driver.enable(drift_limit_radians)?;
        let raw = self.driver.read_feedback().map_err(worker_error)?;
        Ok(self.recovery_observation(&raw))
    }
}

impl RoArmM3Plant {
    fn recovery_observation(&mut self, raw: &FeedbackResponse) -> RecoveryObservation {
        let feedback = self.mapped_feedback(raw);
        let motor_torque = raw
            .torque_switches()
            .iter()
            .enumerate()
            .map(|(index, switch)| (u8::try_from(index + 1).unwrap_or(u8::MAX), *switch == 1))
            .collect();
        RecoveryObservation {
            feedback,
            motor_torque,
            health_issue: None,
        }
    }
}

impl GuardedArm for RoArmM3Plant {
    fn read(&mut self) -> anyhow::Result<(Feedback, Vec<bool>)> {
        let raw = self.driver.read_feedback().map_err(worker_error)?;
        let feedback = self.mapped_feedback(&raw);
        let torque = raw
            .torque_switches()
            .iter()
            .map(|switch| *switch == 1)
            .collect();
        Ok((feedback, torque))
    }

    fn release(&mut self) -> anyhow::Result<()> {
        self.driver.release()?;
        Ok(())
    }
}

fn worker_error(error: WorkerError) -> anyhow::Error {
    let message = error.to_string();
    anyhow::Error::new(error).context(CommunicationFailure(message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hebbian_roarm_m3::MockTransport;

    const FEEDBACK_SAMPLE: &str = r#"{"T":1051,"x":344.9311553,"y":4.762362463,"z":206.9881693,"tit":0.056757289,"b":0.013805827,"s":0,"e":1.61528177,"t":0.012271846,"r":-0.006135923,"g":3.130854788,"tB":-44,"tS":0,"tE":128,"tT":48,"tR":32,"torswitchB":0,"torswitchS":0,"torswitchE":0,"torswitchT":0,"torswitchR":0,"torswitchG":0,"v":1210}"#;

    fn first_feedback(driver: &RoArmM3) -> FeedbackResponse {
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            match driver.read_feedback() {
                Ok(feedback) => return feedback,
                Err(_) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(error) => panic!("{error}"),
            }
        }
    }

    fn plant_with(config: RoArmM3Config, feedback: &str) -> RoArmM3Plant {
        let driver = RoArmM3::open(config.clone(), MockTransport::new([feedback])).unwrap();
        let first = first_feedback(&driver);
        RoArmM3Plant {
            driver,
            config,
            enable_drift_limit_radians: 0.05,
            velocities: [0.0; 5],
            last_positions: None,
            last_time: None,
            gripper_target_firmware: first.gripper,
        }
    }

    #[test]
    fn raw_feedback_reaches_rua_in_urdf_units() {
        let config = RoArmM3Config::new("/dev/fake");
        let mut plant = plant_with(config.clone(), FEEDBACK_SAMPLE);
        let mut feedback = Feedback::default();
        plant.read_feedback_into(&mut feedback).unwrap();
        assert!((feedback.positions[0] - 0.013_805_827).abs() < 1e-12);
        assert!((feedback.positions[2] - 1.615_281_77).abs() < 1e-12);
        let gripper = feedback.gripper_angle.unwrap();
        assert!((gripper - config.gripper.to_urdf(3.130_854_788)).abs() < 1e-12);
        assert!((feedback.voltages_volts[0] - 12.1).abs() < 1e-12);
        assert!(feedback.fault.is_none());
    }

    #[test]
    fn a_low_pack_voltage_becomes_a_plant_fault() {
        let mut config = RoArmM3Config::new("/dev/fake");
        config.min_voltage_volts = 13.0;
        config.max_voltage_volts = 14.0;
        let mut plant = plant_with(config, FEEDBACK_SAMPLE);
        let mut feedback = Feedback::default();
        plant.read_feedback_into(&mut feedback).unwrap();
        assert!(feedback.fault.is_some());
    }
}
