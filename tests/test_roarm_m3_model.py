import tomllib
import xml.etree.ElementTree as ET
from pathlib import Path

import pytest

MODEL_DIRECTORY = Path(__file__).resolve().parents[1] / "robots/roarm-m3"
ARM_JOINTS = ["base", "shoulder", "elbow", "wrist_pitch", "wrist_roll"]
ALL_JOINTS = [*ARM_JOINTS, "gripper"]


def test_the_roarm_m3_model_files_agree_on_the_joint_order() -> None:
    manifest = tomllib.loads((MODEL_DIRECTORY / "robot-assemblies.toml").read_text())
    assert manifest["joint_names"] == ARM_JOINTS
    assert manifest["gripper_joint"] == "gripper"

    urdf = ET.parse(MODEL_DIRECTORY / "robot.urdf").getroot()
    assert [joint.get("name") for joint in urdf.findall("joint")[:6]] == ALL_JOINTS
    mesh_lock = tomllib.loads((MODEL_DIRECTORY / "meshes.lock").read_text())
    referenced = {mesh.get("filename") for mesh in urdf.iter("mesh")}
    assert referenced == {f"meshes/{name}" for name in mesh_lock["files"]}
    assert all(mesh.get("scale") == "0.001 0.001 0.001" for mesh in urdf.iter("mesh"))

    mujoco = pytest.importorskip("mujoco")
    model = mujoco.MjModel.from_xml_path(str(MODEL_DIRECTORY / "robot.xml"))
    names = [
        mujoco.mj_id2name(model, mujoco.mjtObj.mjOBJ_JOINT, index)
        for index in range(model.njnt)
    ]
    assert names == ALL_JOINTS
    assert model.nu == len(ALL_JOINTS)
