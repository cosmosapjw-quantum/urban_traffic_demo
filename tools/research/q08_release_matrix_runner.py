"""Compatibility launcher. Computation and verification run in metroflow-q08-matrix."""
import os
import shutil
import sys
from pathlib import Path


def main():
    native = os.environ.get("METROFLOW_Q08_MATRIX") or shutil.which("metroflow-q08-matrix")
    if not native:
        for index, arg in enumerate(sys.argv[1:], 1):
            if arg == "--bin" and index + 1 < len(sys.argv):
                native = Path(sys.argv[index + 1]).resolve().with_name("metroflow-q08-matrix")
                break
            if arg.startswith("--bin="):
                native = Path(arg.partition("=")[2]).resolve().with_name("metroflow-q08-matrix")
                break
    if not native or not Path(native).is_file():
        raise SystemExit("Build metroflow-q08-matrix or set METROFLOW_Q08_MATRIX")
    os.execv(native, [str(native), *sys.argv[1:]])


if __name__ == "__main__":
    main()
