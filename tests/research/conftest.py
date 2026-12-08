"""Skip collection of quarantined pre-Dec-2026 Python-oracle research tests
unless METROFLOW_ENABLE_PYTHON_ORACLE=1 is set explicitly.

Active Dec-2026 native/morphology/Q06/Q07 research tests (`*202612*.py`) are
always collected and run with zero scientific Python oracle dependency.
"""

from __future__ import annotations

import os
from pathlib import Path


def pytest_ignore_collect(collection_path: Path, config) -> bool:
    if os.environ.get("METROFLOW_ENABLE_PYTHON_ORACLE") == "1":
        return False
    if collection_path.suffix != ".py":
        return False
    name = collection_path.name
    if name == "conftest.py" or "202612" in name:
        return False
    # Nov-2026 archival research tests (direct or transitive `metroflow` Python oracle imports)
    # require METROFLOW_ENABLE_PYTHON_ORACLE=1 per .github/workflows/ci.yml.
    if "_202611" in name:
        return True
    try:
        text = collection_path.read_text(encoding="utf-8", errors="ignore")
    except OSError:
        return False
    for line in text.splitlines():
        s = line.strip()
        if s.startswith("import metroflow") or s.startswith("from metroflow"):
            return True
    return False
