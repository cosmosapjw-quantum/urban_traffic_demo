"""Historical scientific reference tree, not the installed frontend."""
import os as _os
if _os.environ.get("METROFLOW_ENABLE_PYTHON_ORACLE") != "1":
    raise ImportError(
        "Historical Python physics is quarantined. Use the native Rust backend; "
        "METROFLOW_ENABLE_PYTHON_ORACLE=1 is only for explicit archival parity tests."
    )

from .core.state import WorldState, make_empty_world_state

__all__ = ["WorldState", "make_empty_world_state"]
