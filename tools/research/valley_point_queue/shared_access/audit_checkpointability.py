"""Historical refusal arithmetic delegated to the native backend."""
import os
import shutil
import subprocess
import sys
native=os.environ.get("METROFLOW_QIM_TRIP_REPORT") or shutil.which("metroflow-qim-trip-report")
if not native:
    raise SystemExit("metroflow-qim-trip-report required")
subprocess.run([native,"checkpointability",*sys.argv[1:]],check=True)
