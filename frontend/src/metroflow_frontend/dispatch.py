"""Native backend command forwarding; no scientific imports or fallback."""
from pathlib import Path
import os
import shutil
import subprocess
import sys

def main(argv=None):
    args = list(sys.argv[1:] if argv is None else argv)
    directory = os.environ.get("METROFLOW_NATIVE_BIN_DIR")
    # Support the legacy --bin-dir position as well as the global native flag.
    if "--bin-dir" in args:
        i = args.index("--bin-dir")
        if i + 1 == len(args):
            print("Missing Rust binary directory", file=sys.stderr)
            return 2
        directory = args[i + 1]
        del args[i:i + 2]
    if directory:
        p = Path(directory).expanduser() / "metroflow"
        executable = str(p.resolve()) if p.is_file() else None
        args = ["--bin-dir", directory, *args]
    else:
        executable = shutil.which("metroflow")
    if executable is None:
        print("Rust backend metroflow unavailable; no Python fallback.", file=sys.stderr)
        return 127
    try:
        return subprocess.run([executable, *args], check=False).returncode
    except OSError as exc:
        print(f"Rust backend could not execute: {exc}; no Python fallback.", file=sys.stderr)
        return 126

if __name__ == "__main__":
    raise SystemExit(main())
