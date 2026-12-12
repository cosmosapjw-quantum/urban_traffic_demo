"""Expose the native district topology and land-use records to map views."""
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory


FABRIC_RECEIPT = "metroflow_fabric_city_receipt_v1"
BANDS = ("inner", "middle", "outer")


def city_zones(city, receipt=None, *, view=None):
    """Request zones, a placed-resident summary or the projected SVG city layer."""
    if view not in (None, "summary", "layer"):
        raise ValueError("unknown native zone view")
    directory = os.environ.get("METROFLOW_NATIVE_BIN_DIR")
    executable = os.environ.get("METROFLOW_CONTROL") or (
        str((Path(directory).expanduser() / "metroflow").resolve())
        if directory else "metroflow"
    )
    if not directory and not os.environ.get("METROFLOW_CONTROL") and not shutil.which("metroflow"):
        target = Path(os.environ.get("CARGO_TARGET_DIR", Path(__file__).resolve().parents[3] / "target"))
        for profile in ("release", "debug"):
            candidate = target / profile / "metroflow"
            if candidate.is_file():
                executable = str(candidate.resolve())
                break
    with TemporaryDirectory(prefix="metroflow-zones-") as tmp:
        command = [executable, "qim-zones"]
        for name, payload in (("city", city), ("receipt", receipt)):
            if name == "receipt" and payload is None:
                continue
            path = Path(tmp) / f"{name}.json"
            with path.open("w", encoding="utf-8") as stream:
                json.dump(payload, stream, allow_nan=False)
            command.append(str(path))
        if view is not None:
            command.append(f"--{view}")
        try:
            result = subprocess.run(command, capture_output=True, check=False)
        except OSError as exc:
            raise RuntimeError(f"Cannot execute native metroflow at {executable}") from exc
        if result.returncode:
            raise ValueError(result.stderr.decode("utf-8", errors="replace").strip())
        return json.loads(result.stdout)
