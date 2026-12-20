"""Run from the StemBatch checkout after cargo build --locked --release."""
import json
import os
from pathlib import Path
import subprocess

target = Path(os.environ.get("CARGO_TARGET_DIR", "target"))
binary = target / "release" / ("stembatch-rs.exe" if os.name == "nt" else "stembatch-rs")


def select(source, target_role, workspace="work"):
    root = Path(workspace).resolve()
    root.mkdir(exist_ok=True, parents=True)
    result = subprocess.run(
        [binary.resolve(), "select", root, source, target_role], capture_output=True
    )
    if result.returncode:
        raise RuntimeError(result.stderr.decode("utf-8", errors="replace"))
    return json.loads(result.stdout)["options"]


if __name__ == "__main__":
    for choice in select("other", "guitar"):
        print(choice["id"], choice["ready"], choice["model"]["totalBytes"])
        print(choice["model"]["sourceUrl"], choice["model"]["authorTermsUrl"])
