"""Console entry points for the desktop viewer and the existing receipt reader."""
import sys


def dispatch(argv=None):
    args = list(sys.argv[1:] if argv is None else argv)
    if not args or args[0] == "--studio":
        return main(args[1:])
    from metroflow_frontend.__main__ import main as read_receipt
    return read_receipt(args)


def main(argv=None):
    try:
        from . import dynamic
    except ModuleNotFoundError as exc:
        if exc.name.split(".")[0] != "PIL":
            raise
        print("MetroFlow Studio needs Pillow. Run python3 -m pip install '.[studio]' from the checkout.", file=sys.stderr)
        return 2
    try:
        dynamic.main(argv)
    except (ImportError, OSError, ValueError) as exc:
        print(f"MetroFlow Studio: {exc}", file=sys.stderr)
        return 2
    return 0
