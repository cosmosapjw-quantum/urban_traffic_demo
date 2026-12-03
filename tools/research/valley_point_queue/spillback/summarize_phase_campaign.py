"""Print native historical phase-receiving summary; no Python science."""
import os
import shutil
import subprocess
import sys
native=os.environ.get("METROFLOW_QIM_TRIP_REPORT") or shutil.which("metroflow-qim-trip-report")
if not native:
    raise SystemExit("metroflow-qim-trip-report required")
subprocess.run([native,"phase-summary",*sys.argv[1:]],check=True)
