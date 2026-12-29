"""Display native Rust JSON; no simulation or fallback execution."""
import argparse
import json
import sys
from . import presentation, read_receipt
from .replay import render_html
from .spatial import render_spatial_html, render_comparison_html
from .detailed import render_detailed_html
from .stream_view import display_stream


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    if not argv or argv[0] == "--studio":
        from .studio import main as studio_main
        return studio_main(argv[1:])
    parser = argparse.ArgumentParser(prog="metroflow-ui", epilog="Run metroflow-ui without arguments for the desktop viewer. Use metroflow-ui --studio --help for viewer options.")
    parser.add_argument("receipt")
    parser.add_argument("--sha256")
    parser.add_argument("--compare", help="Second native spatial projection for a shared recorded timeline")
    parser.add_argument("--compare-sha256")
    parser.add_argument("--city", help="Authoritative city geometry for detailed paired replay")
    parser.add_argument("--class-stock", help="Native observation of vehicle classes for the first arm")
    parser.add_argument("--compare-class-stock", help="Native observation of vehicle classes for the second arm")
    parser.add_argument("--zones", help="Fabric generator receipt of the same city, naming the districts of its zones")
    parser.add_argument("--time-replay")
    parser.add_argument("--time-replay-sha256")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--raw", action="store_true")
    mode.add_argument("--html", action="store_true")
    mode.add_argument("--stream", action="store_true", help="Display bounded native JSONL from a path or - (stdin)")
    args = parser.parse_args(argv)
    try:
        detail = bool(args.class_stock or args.compare_class_stock or (args.city and args.compare))
        if detail and not (args.city and args.class_stock and args.compare_class_stock and args.compare and args.html):
            raise ValueError("detailed replay needs --html --compare --city --class-stock --compare-class-stock")
        if args.zones and not args.city:
            raise ValueError("--zones needs --city")
        if args.stream:
            if args.sha256 or args.time_replay or args.time_replay_sha256 or args.compare or args.compare_sha256:
                raise ValueError("--stream accepts a native JSONL path or stdin, not receipt-hash or replay options")
            if args.city or args.zones:
                raise ValueError("--city and --zones apply to HTML views only")
            if args.receipt == "-":
                display_stream(sys.stdin.buffer, sys.stdout)
            else:
                with open(args.receipt, "rb") as source:
                    display_stream(source, sys.stdout)
            return 0
        view = read_receipt(args.receipt, args.sha256)
        if args.compare_sha256 and not args.compare:
            raise ValueError("--compare-sha256 requires --compare")
        if args.compare:
            if not args.html or args.time_replay or args.time_replay_sha256:
                raise ValueError("--compare requires spatial --html without a time-replay argument")
            other = read_receipt(args.compare, args.compare_sha256)
            if detail:
                city = read_receipt(args.city, view.payload["city_sha256"])
                if other.payload["city_sha256"] != city.sha256:
                    raise ValueError("comparison city byte identity differs")
                zones = read_receipt(args.zones).payload if args.zones else None
                print(render_detailed_html(view, other, city.payload, read_receipt(args.class_stock).payload, read_receipt(args.compare_class_stock).payload, zones))
            else:
                print(render_comparison_html(view, other))
            return 0
        if args.time_replay_sha256 and not args.time_replay:
            raise ValueError("--time-replay-sha256 requires --time-replay")
        if args.time_replay and (not args.html or view.payload.get("schema") != "metroflow_qim_spatial_v1"):
            raise ValueError("--time-replay requires spatial --html")
        if args.html:
            if view.payload.get("schema") == "metroflow_qim_spatial_v1":
                matched = read_receipt(args.time_replay, args.time_replay_sha256) if args.time_replay else None
                if args.city and not view.payload.get("city_sha256"):
                    raise ValueError("the projection names no city input to bind --city to")
                city = read_receipt(args.city, view.payload.get("city_sha256")).payload if args.city else None
                zones = read_receipt(args.zones).payload if args.zones else None
                print(render_spatial_html(view, matched, city, zones))
            else:
                if args.city or args.zones:
                    raise ValueError("--city and --zones apply to a spatial projection or a detailed comparison")
                print(render_html(view))
        else:
            if args.city or args.zones:
                raise ValueError("--city and --zones apply to HTML views only")
            print(json.dumps(view.payload if args.raw else presentation(view),
                             ensure_ascii=False, indent=2, allow_nan=False))
        return 0
    except (OSError, ValueError) as exc:
        print(str(exc), file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
