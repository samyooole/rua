# Test the RoArm-M3 on real hardware

This is the first hardware runbook for the experimental RoArm-M3 driver. Read the
[driver design](https://github.com/samyooole/hebbian-roarm-m3/blob/main/docs/design.md)
and the [hardware contract](https://github.com/samyooole/hebbian-roarm-m3/blob/main/docs/hardware-contract.md)
before powered motion.

The stock firmware moves all joints to its middle pose at power-on. Clear the
workspace before you switch on the arm.

## What you need

- A RoArm-M3 with the stock ESP32 firmware.
- A 12 V 5 A supply.
- A USB data cable connected to the ESP32 USB port, not a charge-only cable.
- The arm on a clear table, with no payload.
- A physical emergency stop on the 12 V supply. The stock switch is not a
  safety-rated stop.

## 1. Find the serial port

Linux:

```sh
ls /dev/ttyUSB*
```

macOS:

```sh
ls /dev/cu.usbserial-*
```

Use a stable path in the profile. The stock rate is 115200 baud.

## 2. Copy the hardware profile

Copy the example profile and set the port and the measured values:

```sh
mkdir -p "$HOME/.config/rua"
cp examples/mujoco_sim/profiles/roarm-m3-hardware.toml \
  "$HOME/.config/rua/roarm-m3.toml"
```

Edit `$HOME/.config/rua/roarm-m3.toml`. The minimum changes are:

```toml
[roarm_m3]
port = "/dev/ttyUSB0"
joint_signs = [1, 1, 1, 1, 1]
joint_offsets_radians = [0.0, 0.0, 0.0, 0.0, 0.0]
gripper_closed_firmware_radians = 3.14
gripper_open_firmware_radians = 1.08
gripper_closed_urdf_radians = 0.0
gripper_open_urdf_radians = 1.2
min_voltage_volts = 10.0
max_voltage_volts = 13.0
```

The joint signs and offsets are starting values. Confirm them on the arm.

## 3. Build the controller configuration

The maintenance commands take the generated controller configuration, not the
profile:

```sh
uv run cargo run --locked -p hebbian-rua-server -- config \
  --profile "$HOME/.config/rua/roarm-m3.toml" \
  --arm arm --urdf-limits > /tmp/roarm-m3.json
```

Make sure that the output has `"kind": "roarm_m3"` and your port.

## 4. Read state without torque

Power the arm and let the boot pose finish. Then read state:

```sh
uv run cargo run --locked -p hebbian-rua-server -- check-arm \
  --config /tmp/roarm-m3.json
```

The command opens the port, reads one state and prints joint positions, loads,
voltage, gripper angle and any fault. It does not enable torque.

If the port is busy, stop the station or any other serial reader.

## 5. Release torque

If the arm has torque on, release it:

```sh
uv run cargo run --locked -p hebbian-rua-server -- disable \
  --config /tmp/roarm-m3.json
```

The command sends `{"T":210,"cmd":0}` and confirms every torque switch is off.
If it fails, use the vendor web page or a serial terminal to send the same
command. Do not move the arm by hand until every joint is free.

## 6. Confirm the joint mapping

With torque off, move one joint by hand through its safe range. Run `check-arm`
again. The joint position must change in the expected direction.

Update `joint_signs` and `joint_offsets_radians` in the profile until the
positions match the URDF axes. Update the gripper endpoints until 0 is closed
and 1 is open. Regenerate `/tmp/roarm-m3.json` after each change.

## 7. Start the station

Use the profile, not the generated JSON:

```sh
uv run cargo run --locked -p hebbian-rua-server -- serve \
  --local-only-no-remote-cameras \
  --profile "$HOME/.config/rua/roarm-m3.toml" \
  --work-directory /tmp/rua-roarm
```

The station starts with torque off. It launches the guard and the controller.

## 8. Try small motions

Use the CLI in another terminal. Start with one joint and a low speed:

```sh
uv run cargo run --locked -p hebbian-rua-cli -- --server http://127.0.0.1:8792 state
uv run cargo run --locked -p hebbian-rua-cli -- --server http://127.0.0.1:8792 enable arm
uv run cargo run --locked -p hebbian-rua-cli -- --server http://127.0.0.1:8792 \
  move-joints arm --joints-degrees 5,0,90,0,0 --speed-degrees-per-second 10
uv run cargo run --locked -p hebbian-rua-cli -- --server http://127.0.0.1:8792 \
  gripper arm 0.5
uv run cargo run --locked -p hebbian-rua-cli -- --server http://127.0.0.1:8792 disable arm
```

Keep the workspace clear and your hand on the power switch. Increase speed only
after the directions and limits are correct.

## 9. Stop and check

Stop the station with Ctrl-C. The guard must release the arm when the
controller exits. Confirm that the joints are free.

Record:

- The real state rate and command latency.
- The safe joint limits and the elbow upper limit.
- The gripper endpoints.
- The voltage at rest and under load.
- The load values `tB` to `tR` under a known payload.
- The release time after a controller exit.

Replace the placeholder effort limits in the profile with measured values.

## Known limits

- Torque is all-joint. There is no per-joint torque.
- There is no temperature feedback.
- The firmware reports positions but not velocities. The adapter estimates them.
- The vendor load unit is not documented. The example effort limits are
  placeholders.
- The driver sends the joint commands with maximum vendor speed and relies on
  small streamed steps. Use low speeds for the first runs.
- A lost serial port needs a controller restart. The driver does not reopen the
  port inside the crate.
- Do not use WiFi for control.
