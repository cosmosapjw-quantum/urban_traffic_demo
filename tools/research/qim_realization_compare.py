#!/usr/bin/env python3
"""Compatibility frontend for the native metroflow qim-realization-compare command."""

import os
import sys


if __name__ == "__main__":
    native = os.environ.get("METROFLOW_CONTROL") or "metroflow"
    try:
        os.execvp(native, [native, "qim-realization-compare", *sys.argv[1:]])
    except OSError as error:
        raise SystemExit(f"Rust backend required. Set METROFLOW_CONTROL or PATH. {error}") from error
