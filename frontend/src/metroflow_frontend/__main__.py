"""Display native Rust JSON; no simulation or fallback execution."""
import argparse
import json
import sys
from . import presentation, read_receipt


def main(argv=None):
    parser = argparse.ArgumentParser(prog="metroflow-ui")
    parser.add_argument("receipt")
    parser.add_argument("--sha256")
    parser.add_argument("--raw", action="store_true")
    args = parser.parse_args(argv)
    try:
        view = read_receipt(args.receipt, args.sha256)
        print(json.dumps(view.payload if args.raw else presentation(view),
                         ensure_ascii=False, indent=2, allow_nan=False))
        return 0
    except (OSError, ValueError) as exc:
        print(str(exc), file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
