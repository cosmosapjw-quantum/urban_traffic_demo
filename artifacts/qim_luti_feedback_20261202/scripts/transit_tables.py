#!/usr/bin/env python3
"""Display native transit service tables. Usage: transit_tables.py OUT_JSON RUN_JSON..."""
import json
from pathlib import Path
import sys

from native_report import native_rows

if len(sys.argv) < 2:
    raise SystemExit(__doc__)
rows = native_rows("metroflow-qim-transit-plan", "--transit-table",
                   *(p for p in sys.argv[2:] if Path(p).exists()))
Path(sys.argv[1]).write_text(json.dumps(rows, indent=1))
keys = ['transit_completed', 'wait_mean_s', 'wait_p95_s', 'door_to_door_mean_s', 'denied_boardings', 'stranded', 'stranded_after_last_run',
        'planned_bus_km', 'actual_bus_km', 'peak_active_runs', 'passenger_km', 'load_factor', 'bus_legs_on_detour']
for r in rows:
    print(r['run'], {k: (round(r[k], 1) if isinstance(r[k], float) else r[k]) for k in keys})
