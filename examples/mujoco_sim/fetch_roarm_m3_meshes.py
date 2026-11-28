import hashlib
import tomllib
import urllib.error
import urllib.request
from pathlib import Path

REPOSITORY_ROOT = Path(__file__).resolve().parents[2]
MODEL_DIRECTORY = REPOSITORY_ROOT / "robots/roarm-m3"
MESH_DIRECTORY = MODEL_DIRECTORY / "meshes"
LOCK_PATH = MODEL_DIRECTORY / "meshes.lock"


def sha256(content: bytes) -> str:
    return hashlib.sha256(content).hexdigest()


def main() -> None:
    lock = tomllib.loads(LOCK_PATH.read_text())
    base_url = lock["base_url"]
    files: dict[str, str] = lock["files"]
    MESH_DIRECTORY.mkdir(parents=True, exist_ok=True)
    downloaded = 0
    for name, expected in sorted(files.items()):
        destination = MESH_DIRECTORY / name
        if destination.is_file() and sha256(destination.read_bytes()) == expected:
            continue
        url = f"{base_url}/{name}"
        try:
            with urllib.request.urlopen(url, timeout=60) as response:
                content = response.read()
        except (urllib.error.URLError, TimeoutError) as error:
            raise SystemExit(f"Cannot download {url}: {error}") from error
        actual = sha256(content)
        if actual != expected:
            raise SystemExit(
                f"Checksum mismatch for {name}: expected {expected}, got {actual}"
            )
        destination.write_bytes(content)
        downloaded += 1
    print(
        f"RoArm-M3 meshes ready in {MESH_DIRECTORY} "
        f"({downloaded} downloaded, {len(files)} checked)"
    )


if __name__ == "__main__":
    main()
