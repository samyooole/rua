# Simulate the SO-101 with MuJoCo

This fixture runs one or two virtual SO-101 arms using the same station and
control APIs as hardware. Follow the [MuJoCo quickstart](../../docs/simulation.md)
to start the station, launch MuJoCo, and try an example. `pnpm sim:so` from the
repository root starts the station, the plant and the browser viewer together.
The fixture's Python environment installs the published Python SDK.

- [`profiles/`](profiles/) contains the single-arm and bimanual station profiles.
- [`scene.py`](scene.py) assembles the arm and table from the SO-101 model.
- [`run.py`](run.py) is the fixture entry point and opens a live viewer with
  `--viewer`.
- [`sim_plant.py`](sim_plant.py) connects the MuJoCo plant to the station.
- [`camera_server.py`](camera_server.py) serves overview and wrist snapshots.

## Example scope

The fixture supplies simulated arm state, motion, and camera snapshots to a
station. Bring a separate client or agent to send commands. Physical hardware
validation is outside the fixture's scope, including real camera behavior
and motion clearance on your station.

For another simulator, see the [simulator adapter contract](../../docs/simulators.md).
