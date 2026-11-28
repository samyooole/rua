# RoArm-M3 model assets

Model for the Waveshare RoArm-M3, used by the MuJoCo fixture and the simulator
profiles.

The kinematic tree follows the public RoArm-M3 description. The URDF references
the vendor visual meshes under `meshes/` and uses primitive collision boxes. The
MuJoCo model uses primitive geometry only. Run the fetch command before you open
the viewer. Use the model for controller, transport and joint-order tests.
Measure the real arm before using these limits on hardware.

## Files

- `robot.urdf` is the RUA robot description. It has five arm joints and one
  gripper joint. The visual meshes are under `meshes/`.
- `robot.xml` is the MuJoCo model. It has the same joints and actuators.
- `robot-assemblies.toml` selects the model variant and gives the joint order,
  tool frame and jaw closing axis.
- `meshes.lock` pins the vendor mesh files and their SHA-256 digests.
- `meshes/` holds the downloaded vendor meshes. It is ignored by Git.

## Vendor meshes

The vendor files are not redistributed. Prepare them from a source checkout:

```sh
uv run --project examples/mujoco_sim --locked python \
  examples/mujoco_sim/fetch_roarm_m3_meshes.py
```

`pnpm sim:roarm-m3` runs this step before it starts the station. If you start
the station by hand, run the command first. The viewer loads the meshes through
the station's `/model/<arm>/meshes/<name>` route.

The meshes come from the Waveshare ROS2 workspace at revision
`40dbd84b553695212fab713e8465f817ba95454d`. The repository has no license file,
so keep the files local. See [NOTICE.md](NOTICE.md).

## Frames and limits

The URDF root `base_link` is at the shoulder axis. The profile places it at
`z = 0.0701 m` above the table.

Joint order is base, shoulder, elbow, wrist_pitch, wrist_roll, then gripper.
The arm limits follow the values validated on hardware in the source model.
The elbow range is `0` to `2.95 rad`. The gripper range is `0` closed to `1.2`
open.

The tool frame is `hand_tcp`, fixed to `link5` at `z = 0.115428 m`. The gripper
joint moves the jaw but not the tool frame.

## Model source

The kinematic tree and primitive geometry are derived from the `roarm-mcp`
model, which is Apache-2.0. The vendor visual meshes come from the Waveshare
ROS2 workspace and have no license. See [NOTICE.md](NOTICE.md) and
[LICENSE.txt](LICENSE.txt).

The source reports a tool position match to the firmware within 3 mm at three
poses on one arm. That is one measurement. It is not a calibration for every
unit.
