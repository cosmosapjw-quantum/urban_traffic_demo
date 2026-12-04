"""Frontend contract: forward to Rust and preserve exit status, never solve."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from metroflow_frontend import dispatch

class NativeDispatchTests(unittest.TestCase):
    def test_no_native_binary_is_typed_failure(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(dispatch.main(["--bin-dir",d,"native","two-speed"]),127)

    def test_forward_unchanged_arguments_and_exit(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/"metroflow";p.write_text("fixture")
            with patch("metroflow_frontend.dispatch.subprocess.run") as run:
                run.return_value.returncode=19
                self.assertEqual(dispatch.main(["native","--bin-dir",d,"two-speed","run","a b.json","out.json","cached","1"]),19)
                run.assert_called_once_with([str(p.resolve()),"--bin-dir",d,"native","two-speed","run","a b.json","out.json","cached","1"],check=False)

    def test_q04_commands_forward_paths_and_native_exit_without_science(self):
        with tempfile.TemporaryDirectory() as directory:
            executable = Path(directory) / "metroflow"
            executable.write_text("fixture")
            cases = [
                ["full-q04", "plan", "new jobs.json"],
                ["full-q04-entry", "frozen contract.json", "old raw", "new entry"],
                ["full-q04-fixtures", "new allocation.json"],
                ["full-q04-audit", "actual campaign", "frozen bins", "new audit.json"],
            ]
            for command in cases:
                with self.subTest(command=command):
                    arguments = ["native", "qim-luti", *command]
                    with patch("metroflow_frontend.dispatch.subprocess.run") as run:
                        run.return_value.returncode = 23
                        code = dispatch.main(["--bin-dir", directory, *arguments])
                        self.assertEqual(code, 23)
                        run.assert_called_once_with(
                            [str(executable.resolve()), "--bin-dir", directory, *arguments],
                            check=False)

    def test_q04_real_native_control_chain_without_physical_days(self):
        # Optional integration check uses actual reviewed binaries, never fake
        # scientific stdout. C03 emits only a plan; C04 evaluates tiny fixtures.
        control = os.environ.get("METROFLOW_Q04_CONTROL_BIN")
        c03 = os.environ.get("METROFLOW_Q04_C03_LUTI_BIN")
        c04 = os.environ.get("METROFLOW_Q04_C04_LUTI_BIN")
        if not all((control, c03, c04)):
            self.skipTest("provide actual control/C03/C04 binaries for native forwarding")
        import json

        for label, native, command in (
            ("frozen-c03", c03, ["full-q04", "plan"]),
            ("validator-c04", c04, ["full-q04-fixtures"]),
        ):
            with self.subTest(binary=label), tempfile.TemporaryDirectory() as directory:
                bundle = Path(directory)
                (bundle / "metroflow").symlink_to(Path(control).resolve(strict=True))
                (bundle / "metroflow-qim-luti").symlink_to(Path(native).resolve(strict=True))
                output = bundle / "native_receipt.json"
                completed = subprocess.run(
                    [sys.executable, "-m", "metroflow.v1", "--bin-dir", directory,
                     "native", "qim-luti", *command, str(output)],
                    capture_output=True, text=True, check=False)
                self.assertEqual(completed.returncode, 0, completed.stderr)
                report = json.loads(output.read_bytes())
                if label == "frozen-c03":
                    self.assertEqual(report["schema"], "full_q04_jobs_v1")
                    self.assertEqual(len(report["jobs"]), 13)
                else:
                    self.assertEqual(report["schema"],
                                     "metroflow-full-q04-native-allocation-fixtures-v1")
                    self.assertIs(report["passed"], True)
                    self.assertEqual(report["physical_days_launched"], 0)
