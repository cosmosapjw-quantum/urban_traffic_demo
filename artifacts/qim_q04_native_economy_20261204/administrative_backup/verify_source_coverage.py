#!/usr/bin/env python3
"""Verify old advertised object/tree coverage in an independently restored local repository."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("inventory", type=Path)
    p.add_argument("restored_repository", type=Path)
    p.add_argument("output", type=Path)
    args = p.parse_args()
    inventory_bytes = args.inventory.read_bytes()
    inventory = json.loads(inventory_bytes)

    def git(*argv):
        return subprocess.check_output(["git", "-C", str(args.restored_repository), *argv], text=True).strip()

    git("fsck", "--full", "--strict")
    alternate = Path(git("rev-parse", "--git-path", "objects/info/alternates"))
    if not alternate.is_absolute():
        alternate = args.restored_repository / alternate
    if alternate.exists() and alternate.read_text().strip():
        raise ValueError("restored repository uses an alternates dependency")
    expected = {}
    for entry in inventory["entries"]:
        for row in entry["heads"]:
            previous = expected.setdefault(row["object"], row["tree"])
            if previous != row["tree"]:
                raise ValueError("inventory contains inconsistent tree identities")
    checked = []
    for sha, tree in sorted(expected.items()):
        actual = git("rev-parse", sha + "^{tree}")
        if actual != tree:
            raise ValueError("historical source tree mismatch: " + sha)
        checked.append({"object": sha, "tree": tree})
    output = {
        "schema": 1, "status": "OLD_ADVERTISED_SOURCE_COVERAGE_VERIFIED",
        "inventory_sha256": hashlib.sha256(inventory_bytes).hexdigest(),
        "restored_repository": str(args.restored_repository.absolute()),
        "restored_head": git("rev-parse", "HEAD"),
        "bundle_entries": len(inventory["entries"]),
        "advertised_ref_occurrences": sum(len(e["heads"]) for e in inventory["entries"]),
        "unique_historical_objects": len(checked),
        "object_tree_coverage": checked,
        "git_fsck_full_strict_exit": 0,
        "alternates": False,
        "scope": "source content/commit/tree coverage; not old bundle-byte identity or raw archive coverage",
    }
    args.output.write_text(json.dumps(output, indent=2) + "\n")
    print(json.dumps({k: v for k, v in output.items() if k != "object_tree_coverage"}, indent=2))


if __name__ == "__main__":
    main()
