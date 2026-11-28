# Simulate the SO-101 with MuJoCo

This fixture runs one or two virtual SO-101 arms using the same station and
control APIs as hardware. Follow the [MuJoCo quickstart](../../docs/simulation.md)
to start the station, launch MuJoCo, and try an example. `pnpm sim:so` from the
repository root starts the station, the plant and the browser viewer together.
The fixture's Python environment installs the published Python SDK.

- [`profiles/`](profiles/) contains the single-arm and bimanual station profiles.
- [`scene.py`](scene.py) assembles the arm and table from the selected model.
- [`run.py`](run.py) is the fixture entry point and opens a live viewer with
  `--viewer`.
- [`sim_plant.py`](sim_plant.py) connects the MuJoCo plant to the station.
- [`camera_server.py`](camera_server.py) serves overview and wrist snapshots.

## RoArm-M3

`pnpm sim:roarm-m3` starts the station, the plant and the viewer with
[`profiles/roarm-m3.toml`](profiles/roarm-m3.toml). The command first runs
`fetch_roarm_m3_meshes.py`, which downloads the vendor STL files into
[`robots/roarm-m3/meshes/`](../../robots/roarm-m3/README.md). Those files have
no redistribution license and stay out of Git.

The viewer uses the vendor meshes. The MuJoCo physics model uses primitive
geometry. The profile runs at 20 Hz to match the stock ESP32 bridge, and the
model adds a 43 ms command delay.

The fixture selects the arm model from the profile's URDF directory. SO-101
profiles use the pinned soft-gripper model. RoArm-M3 profiles use the local
model and its downloaded meshes.

## Example scope

The fixture supplies simulated arm state, motion, and camera snapshots to a
station. Bring a separate client or agent to send commands. Physical hardware
validation is outside the fixture's scope, including real camera behavior
and motion clearance on your station.

For another simulator, see the [simulator adapter contract](../../docs/simulators.md).
