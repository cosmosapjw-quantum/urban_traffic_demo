"""Bundle the desktop viewer and a narrow allowlist of Rust observations in wheels."""
from pathlib import Path
from setuptools.command.build_py import build_py

CITY_INPUTS = {
    "river_weekday_s17": "polycentric_river_s17",
    "coastal_weekend_s41": "coastal_port_s41",
    "valley_weekday_s7": "valley_city_s7",
}


def observations():
    yield from ("desktop.py", "dynamic.py", "results/effects.csv",
                "rivertrace/dynamic/summary.json", "rivertrace/results/summary.json")
    for city, geometry in CITY_INPUTS.items():
        yield f"maps/primary_{geometry}.json.xz"
        for name in ("view/replay.json.gz", "view/changes.csv", "source/mm.json",
                     "base.controls.json", "alt.controls.json", "dynamic.json.gz"):
            yield f"{city}/{name}"


class BuildStudio(build_py):
    def run(self):
        super().run()
        source = Path(__file__).resolve().parents[3] / "experiments" / "dynamic_traffic"
        if not source.is_dir():
            # Standalone archival frontend trees still support plain JSON receipts.
            return
        dest = Path(self.build_lib) / "metroflow_frontend" / "studio"
        for name in observations():
            self.mkpath(str((dest / name).parent))
            self.copy_file(str(source / name), str(dest / name))
