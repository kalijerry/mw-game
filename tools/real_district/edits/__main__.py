"""Run block-only district comparisons with JSON snapshots and review files."""

import argparse
import json
from pathlib import Path

from . import diff, rebase


def read_json(path):
    return json.loads(Path(path).read_text(encoding="utf-8-sig"))


def blocks(snapshot):
    return {(x, y, z): material for x, y, z, material in snapshot["blocks"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    compare = commands.add_parser("compare", help="compare base and exported work snapshots")
    compare.add_argument("base")
    compare.add_argument("manual")
    compare.add_argument("--bounds", nargs=6, type=int, metavar="COORD")
    preview = commands.add_parser("preview", help="review a patch against an updated base")
    preview.add_argument("patch")
    preview.add_argument("base")
    preview.add_argument("--choices", help="JSON rows with cell and choice fields")
    args = parser.parse_args()
    base = read_json(args.base)
    if args.command == "compare":
        manual = read_json(args.manual)
        if "version" in manual and manual["version"] != base["version"]:
            parser.error("the exported work copy and base must have the same version")
        patch = diff(base["version"], blocks(base), blocks(manual), base.get("objects", ()), args.bounds)
    else:
        choices = {tuple(row["cell"]): row["choice"] for row in read_json(args.choices)} if args.choices else {}
        patch, _ = rebase(read_json(args.patch), base["version"], blocks(base), base.get("objects", ()), choices)
    print(json.dumps(patch, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
