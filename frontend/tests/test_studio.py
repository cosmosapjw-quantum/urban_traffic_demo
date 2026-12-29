"""Check wheel contents and CLI routing without requiring Pillow, Tk or an X server."""
import importlib.util
from pathlib import Path
from unittest import TestCase
from unittest.mock import patch

from metroflow_frontend.__main__ import main


class StudioDispatch(TestCase):
    def test_default_and_explicit_arguments(self):
        with patch("metroflow_frontend.studio.main", return_value=7) as launch:
            self.assertEqual(main([]), 7)
            launch.assert_called_once_with([])
            args = ["--city", "1", "--week", "0", "--sample", "288"]
            self.assertEqual(main(["--studio", *args]), 7)
            launch.assert_called_with(args)

    def test_offline_replays_and_control_tables(self):
        module = importlib.util.find_spec("metroflow_frontend.studio.dynamic")
        self.assertIsNotNone(module)
        base = Path(module.origin).parent
        for city in ("river_weekday_s17", "coastal_weekend_s41", "valley_weekday_s7"):
            for name in ("dynamic.json.gz", "view/replay.json.gz", "view/changes.csv",
                         "source/mm.json", "base.controls.json", "alt.controls.json"):
                self.assertTrue((base/city/name).is_file(), (city, name))
        self.assertEqual(len(list((base/"maps").glob("*.json.xz"))), 3)
        for path in ("desktop.py", "results/effects.csv", "rivertrace/dynamic/summary.json",
                     "rivertrace/results/summary.json"):
            self.assertTrue((base/path).is_file(), path)
