#!/usr/bin/env python3
"""Geometry audit of a generated metroflow_city_v1 snapshot: the four open issues of the grown
generator (docs/research/CITY_MORPHOLOGY_20261207.md, section 9.1).

usage: city_fabric_audit.py CITY_JSON [LABEL]

  corners      smallest angle between two streets at a junction (first 15 m of each street);
               counts under 30 and 20 degrees (30 degrees is the subdivision engine's ANGLE)
  small_faces  blocks under 520 m2 (the engine's smallest face)
  open_spurs   dead-end sections inside the ring of an open-space block
  corridor     longest junction-free run of surface sections along the ground (frozen: 800 m)
Prints one JSON line.
"""
import subprocess
import sys

if __package__:
    from .fabric_calibration import native_bin
else:
    from fabric_calibration import native_bin


def main(path, label=None):
    command = [native_bin(), "audit", path]
    if label:
        command.append(label)
    print(subprocess.check_output(command, text=True), end="")


if __name__ == "__main__":
    main(*sys.argv[1:3])
