#!/usr/bin/env python3
"""Restore historical MetroFlow source from a verified standalone bundle chain.

Administrative restoration only; no simulation or scientific computation.
Keep beside SOURCE_BUNDLE_CHAIN.json and source_bundle_candidates.json.
An old archive directory's source-bundle bytes are explicitly superseded, not
reproduced. Commit/tree identities and advertised historical refs are restored.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(4 * 1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", help="old backup directory/path/basename, or CURRENT")
    parser.add_argument("destination", type=Path, help="new nonexistent destination")
    parser.add_argument("--ref", help="historical advertised branch/ref to select")
    parser.add_argument("--worktree", action="store_true", help="create a working checkout; default is bare")
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    config = json.loads((here / "SOURCE_BUNDLE_CHAIN.json").read_text())
    inventory_path = here / config.get("inventory", "source_bundle_candidates.json")
    if digest(inventory_path) != config["inventory_sha256"]:
        raise ValueError("historical source inventory SHA-256 mismatch")
    inventory = json.loads(inventory_path.read_text())
    if args.archive == "CURRENT":
        current = config["current"]
        entry = {
            "archive_directory": str(here),
            "path": "CURRENT",
            "heads": [{"ref": current["ref"], "object": current["commit"], "tree": current["tree"]}],
            "default_ref": current["ref"], "default_commit": current["commit"],
        }
    else:
        entries = [e for e in inventory["entries"] if args.archive in
                   (e["path"], e["archive_directory"], Path(e["archive_directory"]).name)]
        if len(entries) != 1:
            raise ValueError(f"archive key must identify one entry; matched {len(entries)}")
        entry = entries[0]
    by_ref = {h["ref"]: h for h in entry["heads"]}
    if args.ref is not None:
        selected_ref = args.ref if args.ref in by_ref else "refs/heads/" + args.ref
        if selected_ref not in by_ref:
            raise ValueError("ref not advertised by the historical bundle: " + ", ".join(sorted(by_ref)))
        selected_commit = by_ref[selected_ref]["object"]
    else:
        selected_ref = entry["default_ref"]
        selected_commit = entry["default_commit"]
        if selected_commit is None:
            raise ValueError("historical primary ref is ambiguous; choose --ref from: " + ", ".join(sorted(by_ref)))
    bundles = []
    for item in config["bundles"]:
        path = (here / item["file"]).resolve()
        if not path.is_relative_to(here):
            raise ValueError("bundle paths must remain inside the consolidated backup")
        if digest(path) != item["sha256"]:
            raise ValueError("bundle SHA-256 mismatch: " + str(path))
        bundles.append((path, item["sha256"]))
    if not bundles:
        raise ValueError("empty source bundle chain")

    destination = args.destination.absolute()
    if destination.exists() or destination.is_symlink():
        raise ValueError("destination must not already exist: " + str(destination))
    init = ["git", "init"]
    if not args.worktree:
        init.append("--bare")
    subprocess.run(init + [str(destination)], check=True)
    git_dir = destination / ".git" if args.worktree else destination

    def git(*argv, capture=False):
        result = subprocess.run(["git", "--git-dir=" + str(git_dir), *argv],
                                check=True, text=True, capture_output=capture)
        return result.stdout.strip() if capture else None

    # A new repo starts without alternates. Fetch from verified local bundles only.
    for bundle, _ in bundles:
        git("bundle", "verify", str(bundle))
        git("fetch", "--no-tags", str(bundle), "+refs/*:refs/source-archive/*")
    coverage = []
    for head in entry["heads"]:
        obj, ref = head["object"], head["ref"]
        git("cat-file", "-e", obj + "^{object}")
        actual_tree = git("rev-parse", obj + "^{tree}", capture=True)
        if actual_tree != head["tree"]:
            raise ValueError("historical tree mismatch: " + ref)
        if ref.startswith("refs/"):
            git("check-ref-format", ref)
            git("update-ref", ref, obj)
        coverage.append({"ref": ref, "object": obj, "tree": actual_tree})
    if selected_ref and selected_ref.startswith("refs/heads/"):
        git("symbolic-ref", "HEAD", selected_ref)
    else:
        git("update-ref", "--no-deref", "HEAD", selected_commit)
    if args.worktree:
        # Only the freshly-created destination is populated; no existing checkout is altered.
        subprocess.run(["git", "-C", str(destination), "reset", "--hard", selected_commit], check=True)
    if git("rev-parse", "HEAD", capture=True) != selected_commit:
        raise ValueError("selected historical HEAD mismatch")
    git("fsck", "--full", "--strict")
    receipt = {
        "schema": 1, "status": "SOURCE_CONTENT_RESTORED",
        "identity": "Git commit/tree and historical advertised refs; not original bundle bytes",
        "archive": entry["archive_directory"], "entry": entry["path"],
        "selected_ref": selected_ref, "selected_commit": selected_commit,
        "selected_tree": git("rev-parse", "HEAD^{tree}", capture=True),
        "destination": str(destination), "bare": not args.worktree,
        "bundles": [{"file": str(p), "sha256": sha} for p, sha in bundles],
        "advertised_ref_coverage": coverage,
        "fsck_full_strict_exit": 0,
        "raw_evidence": "unchanged and restored separately from the original raw archives",
    }
    receipt_path = git_dir / "SOURCE_RESTORATION_RECEIPT.json"
    receipt_path.write_text(json.dumps(receipt, indent=2) + "\n")
    print(json.dumps({"status": receipt["status"], "head": selected_commit,
                      "tree": receipt["selected_tree"], "receipt": str(receipt_path)}, indent=2))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as exc:
        print("source restoration failed: " + str(exc), file=sys.stderr)
        sys.exit(1)
