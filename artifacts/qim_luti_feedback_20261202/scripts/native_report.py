"""Launch the native LUTI reporting binary and render its serialized outputs."""
import json
import os
from pathlib import Path
import shutil
import subprocess


def native_rows(binary, *arguments):
    bindir = os.getenv("METROFLOW_NATIVE_BIN_DIR")
    executable = str(Path(bindir).expanduser() / binary) if bindir else shutil.which(binary)
    if not executable:
        raise SystemExit(f"{binary} unavailable. Set METROFLOW_NATIVE_BIN_DIR.")
    proc = subprocess.run([executable, *arguments], stdout=subprocess.PIPE)
    if proc.returncode:
        raise SystemExit(proc.returncode)
    return json.loads(proc.stdout)


def report(mode, directory, names=()):
    return native_rows("metroflow-qim-luti-report", mode, directory, *names)


def save(output, value):
    with open(output, "w", encoding="utf-8") as stream:
        json.dump(value, stream, indent=1)
