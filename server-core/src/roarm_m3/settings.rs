//! RoArm-M3 hardware settings from a robot profile.

use std::time::Duration;

use anyhow::ensure;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use hebbian_roarm_m3::{GripperMapping, JointMapping, RoArmM3Config};

const DEFAULT_BAUD_RATE: u32 = 115_200;

fn default_baud_rate() -> u32 {
    DEFAULT_BAUD_RATE
}

fn default_read_timeout() -> f64 {
    0.25
}

fn default_write_timeout() -> f64 {
    0.1
}

fn default_maximum_state_age() -> f64 {
    0.1
}

fn default_torque_confirm_timeout() -> f64 {
    1.0
}

/// The `[roarm_m3]` section of a robot profile and its resolved controller
/// configuration.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RoArmM3Settings {
    pub port: String,
    #[serde(default = "default_baud_rate")]
    pub baud_rate: u32,
    #[serde(default = "default_read_timeout")]
    pub read_timeout_seconds: f64,
    #[serde(default = "default_write_timeout")]
    pub write_timeout_seconds: f64,
    #[serde(default = "default_maximum_state_age")]
    pub maximum_state_age_seconds: f64,
    #[serde(default = "default_torque_confirm_timeout")]
    pub torque_confirm_timeout_seconds: f64,
    pub joint_signs: Vec<i8>,
    pub joint_offsets_radians: Vec<f64>,
    pub gripper_closed_firmware_radians: f64,
    pub gripper_open_firmware_radians: f64,
    pub gripper_closed_urdf_radians: f64,
    pub gripper_open_urdf_radians: f64,
    pub min_voltage_volts: f64,
    pub max_voltage_volts: f64,
}

impl RoArmM3Settings {
    /// # Errors
    /// The port, rate, timings, joint mapping, gripper mapping or voltage range
    /// cannot describe a usable arm.
    pub fn validate(&self, joint_count: usize) -> anyhow::Result<()> {
        ensure!(!self.port.trim().is_empty(), "The RoArm-M3 port is empty");
        ensure!(
            self.baud_rate > 0,
            "The RoArm-M3 baud rate must be positive"
        );
        ensure!(
            [
                self.read_timeout_seconds,
                self.write_timeout_seconds,
                self.maximum_state_age_seconds,
                self.torque_confirm_timeout_seconds,
            ]
            .iter()
            .all(|value| value.is_finite() && *value > 0.0),
            "The RoArm-M3 timeouts must be positive and finite"
        );
        ensure!(
            self.joint_signs.len() == joint_count
                && self.joint_offsets_radians.len() == joint_count,
            "The RoArm-M3 needs one sign and one offset per arm joint"
        );
        ensure!(
            self.joint_signs
                .iter()
                .all(|sign| *sign == 1 || *sign == -1),
            "RoArm-M3 joint signs must be 1 or -1"
        );
        ensure!(
            self.joint_offsets_radians
                .iter()
                .all(|offset| offset.is_finite()),
            "RoArm-M3 joint offsets must be finite"
        );
        ensure!(
            [
                self.gripper_closed_firmware_radians,
                self.gripper_open_firmware_radians,
                self.gripper_closed_urdf_radians,
                self.gripper_open_urdf_radians,
            ]
            .iter()
            .all(|value| value.is_finite()),
            "RoArm-M3 gripper endpoints must be finite"
        );
        ensure!(
            (self.gripper_open_firmware_radians - self.gripper_closed_firmware_radians).abs()
                > f64::EPSILON
                && (self.gripper_open_urdf_radians - self.gripper_closed_urdf_radians).abs()
                    > f64::EPSILON,
            "The RoArm-M3 gripper range is empty"
        );
        ensure!(
            self.min_voltage_volts.is_finite()
                && self.max_voltage_volts.is_finite()
                && self.min_voltage_volts > 0.0
                && self.max_voltage_volts > self.min_voltage_volts,
            "The RoArm-M3 voltage range is empty or not finite"
        );
        Ok(())
    }

    /// # Errors
    /// The settings are invalid or cannot become a runtime configuration.
    pub fn runtime_config(&self) -> anyhow::Result<RoArmM3Config> {
        self.validate(self.joint_signs.len())?;
        let mut config = RoArmM3Config::new(&self.port);
        config.baud_rate = self.baud_rate;
        config.read_timeout = Duration::from_secs_f64(self.read_timeout_seconds);
        config.write_timeout = Duration::from_secs_f64(self.write_timeout_seconds);
        config.maximum_state_age = Duration::from_secs_f64(self.maximum_state_age_seconds);
        config.torque_confirm_timeout =
            Duration::from_secs_f64(self.torque_confirm_timeout_seconds);
        config.joints = self
            .joint_signs
            .iter()
            .zip(&self.joint_offsets_radians)
            .map(|(sign, offset_radians)| JointMapping {
                sign: *sign,
                offset_radians: *offset_radians,
            })
            .collect();
        config.gripper = GripperMapping {
            closed_firmware_radians: self.gripper_closed_firmware_radians,
            open_firmware_radians: self.gripper_open_firmware_radians,
            closed_urdf_radians: self.gripper_closed_urdf_radians,
            open_urdf_radians: self.gripper_open_urdf_radians,
        };
        config.min_voltage_volts = self.min_voltage_volts;
        config.max_voltage_volts = self.max_voltage_volts;
        config.validate()?;
        Ok(config)
    }
}
