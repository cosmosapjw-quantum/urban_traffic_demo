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
