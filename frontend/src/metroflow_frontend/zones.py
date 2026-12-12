"""Expose the native district topology and land-use records to map views."""
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


FABRIC_RECEIPT = "metroflow_fabric_city_receipt_v1"
BANDS = ("inner", "middle", "outer")


def city_zones(city, receipt=None):
    """Request central-first zones from the same Rust command as the CLI."""
    directory = os.environ.get("METROFLOW_NATIVE_BIN_DIR")
    executable = os.environ.get("METROFLOW_CONTROL") or (
        str((Path(directory).expanduser() / "metroflow").resolve())
        if directory else "metroflow"
    )
    with TemporaryDirectory(prefix="metroflow-zones-") as tmp:
        command = [executable, "qim-zones"]
        for name, payload in (("city", city), ("receipt", receipt)):
            if name == "receipt" and payload is None:
                continue
            path = Path(tmp) / f"{name}.json"
            with path.open("w", encoding="utf-8") as stream:
                json.dump(payload, stream, allow_nan=False)
            command.append(str(path))
        try:
            result = subprocess.run(command, capture_output=True, check=False)
        except OSError as exc:
            raise RuntimeError(f"Cannot execute native metroflow at {executable}") from exc
        if result.returncode:
            raise ValueError(result.stderr.decode("utf-8", errors="replace").strip())
        return json.loads(result.stdout)
