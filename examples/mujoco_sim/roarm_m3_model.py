from pathlib import Path

REPOSITORY_ROOT = Path(__file__).resolve().parents[2]
MODEL_PATH = REPOSITORY_ROOT / "robots/roarm-m3/robot.xml"
CAMERA_FRAME = "link5"


def simulated_arm_model() -> tuple[Path, str]:
    if not MODEL_PATH.is_file():
        raise FileNotFoundError(f"The RoArm-M3 MuJoCo model is missing: {MODEL_PATH}")
    return MODEL_PATH, CAMERA_FRAME
