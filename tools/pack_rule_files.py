"""Rules that live one file per topic, so two branches adding icons do not edit the same lines.

`tools/pack_rules/<kind>/<topic>.txt` holds one rule per line in the format of the main table of
that kind (`item`: pack_item_rules, `tech`: pack_tech_rules). Keys are spelled out, joined with
`|`: no wildcards, so a topic file can never catch another topic's names. These rules are read
before the main table. Blank lines and lines starting with `#` are skipped."""
import re
from pathlib import Path

FOLDER = Path(__file__).resolve().parent / "pack_rules"
NAMES = re.compile(r"[a-z0-9_]+(\|[a-z0-9_]+)*")


def topic_rules(kind, folder=FOLDER):
    """The rule lines of every topic file of this kind, in file name order."""
    lines, owner = [], {}
    for path in sorted((folder / kind).glob("*.txt")):
        for line in path.read_text(encoding="utf-8").splitlines():
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            keys, bar, look = line.partition(" | ")
            if not bar or not look or not NAMES.fullmatch(keys):
                raise ValueError(f"{path.name}: a rule is `name|name | look`, got {line!r}")
            for key in keys.split("|"):
                if key in owner:
                    raise ValueError(f"{key} has a rule in both {owner[key]} and {path.name}")
                owner[key] = path.name
            lines.append(line)
    return lines


def topic_keys(kind, topic, folder=FOLDER):
    """Every key one topic file has a rule for, in file order."""
    lines = (folder / kind / f"{topic}.txt").read_text(encoding="utf-8").splitlines()
    rules = [line for line in map(str.strip, lines) if line and not line.startswith("#")]
    return tuple(key for line in rules for key in line.partition(" | ")[0].split("|"))
