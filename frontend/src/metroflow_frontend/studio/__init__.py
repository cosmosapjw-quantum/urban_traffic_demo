"""Launch the Tk viewer without loading Pillow on the receipt CLI."""
from pathlib import Path
import sys

# In a source checkout, use the very same modules and data as the standalone viewer.
# Do not search the working directory or import code from a user-selected data root.
_here = Path(__file__).resolve().parent
if not (_here / "dynamic.py").is_file() and _here.parts[-4:] == (
    "frontend", "src", "metroflow_frontend", "studio"
):
    __path__.append(str(_here.parents[3] / "experiments" / "dynamic_traffic"))


def main(argv=None):
    try:
        from . import dynamic
    except ModuleNotFoundError as exc:
        if exc.name not in {"PIL", "PIL.Image", "PIL.ImageFont"}:
            raise
        print("MetroFlow Studio needs Pillow. Run python3 -m pip install './frontend[studio]' from the checkout.", file=sys.stderr)
        return 2
    except ImportError as exc:
        print(f"Studio files unavailable ({exc}). Install from a complete MetroFlow checkout.", file=sys.stderr)
        return 2
    try:
        dynamic.main(argv)
    except (ImportError, OSError, ValueError) as exc:
        print(f"MetroFlow Studio: {exc}", file=sys.stderr)
        return 2
    return 0
