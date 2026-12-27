"""Wild animals as data: one record per species in `crates/mw-fauna/data/*.json`
drives the model, the colours and the display names; the game rules read the
same records."""
import json
from pathlib import Path

DATA = Path(__file__).resolve().parent.parent / "crates/mw-fauna/data"
LANGS = {"zh_cn": "zh", "en_us": "en"}
SLOTS = 6

# Shared colours, so a hundred species do not need a hundred sets of tiles.
# Append at the end: the position seeds the tile's patches.
PALETTE = {
    "elk_grey": "#8f7f74", "frost_white": "#e9e4da", "antler_bone": "#d8d0bd", "umber": "#3a302c",
    "frost_blue": "#b9c6cc", "ink": "#1c1a18", "sand": "#c9a46e", "cream": "#efe0c0",
    "sand_dark": "#a9895c", "bark": "#54402e", "rose": "#d99a86", "boar_brown": "#6d4f3b",
    "boar_tan": "#a98566", "tusk": "#e8dfc6", "boar_dark": "#2f2621", "snout_pink": "#c28b7e",
    "rust": "#a0703f", "straw": "#c9a374", "russet": "#8a5f36", "russet_deep": "#8a5c32",
    "white": "#f4f1ea", "black": "#2a2826", "grey": "#8b8b88", "slate": "#5c636b",
    "tawny": "#d29a4c", "orange": "#cf6f2e", "red": "#b4453a", "olive": "#6f7a3c",
    "leaf": "#5e8f4a", "teal": "#3f8a8a", "gold": "#e0b23e", "pink": "#e39aa0",
}


def records():
    """Every species record, in file order."""
    out = []
    for path in sorted(DATA.glob("*.json")):
        out += json.loads(path.read_text(encoding="utf-8"))
    return out


def tiles(record):
    """The six tile keys of a species, in slot order."""
    colors = record["colors"]
    if len(colors) != SLOTS or any(c not in PALETTE for c in colors):
        raise ValueError(f"{record['key']}: colors must be {SLOTS} names from the palette, got {colors}")
    return [f"base:creature_c_{c}" for c in colors]


def write_names(out):
    """Writes `play.fauna.*` lines: keys already in the main table stay there, new ones go to lang/<locale>/fauna.txt."""
    for lang, field in LANGS.items():
        path = Path(out) / "lang" / f"{lang}.txt"
        if not path.exists():
            continue
        wanted = {f"play.fauna.{r['key']}": r[field] for r in records()}
        lines = path.read_text(encoding="utf-8").split("\n")
        here = {line.split("=")[0].strip() for line in lines if line.startswith("play.fauna.")}
        at = next((i for i, line in enumerate(lines) if line.startswith("play.fauna.")), None)
        kept = [line for line in lines if not line.startswith("play.fauna.")]
        if at is None:
            at = len(kept) - 1
        kept[at:at] = [f"{key} = {name}" for key, name in wanted.items() if key in here]
        path.write_text("\n".join(kept), encoding="utf-8")
        extra = "".join(f"{key} = {name}\n" for key, name in wanted.items() if key not in here)
        topic = path.parent / lang / "fauna.txt"
        if extra:
            topic.parent.mkdir(exist_ok=True)
            topic.write_text(extra, encoding="utf-8", newline="\n")
        else:
            topic.unlink(missing_ok=True)
