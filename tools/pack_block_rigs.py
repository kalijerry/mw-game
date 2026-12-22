"""Which blocks of the default pack stand in the world as a machine rig, and which cells they take.

Every `pack_rigs_<topic>.py` is on its own: nothing here lists them, so a new topic is one new file.
Besides `RIGS` (name to maker) a topic may say

- `BLOCKS`: block name to rig name, for machines that stand where they are placed;
- `LOOSE`: rigs that client code places itself, such as the moving parts of a finished structure;
- `CELLS`: how a machine's cells follow from its rig. `"box"` (the default) takes the whole box,
  `"shape"` only what the still body fills, `"spun"` also the drums that turn in place, and `None`
  leaves the cells to the module that registers the block;
- `GAPS`: for `"box"`, rig name to the cells that stay free, counted from west, bottom, north.

A topic without `BLOCKS` and `LOOSE` holds samples and parts for others; the pack leaves it out."""
import re

from gen_rigs import dump, topics
from pack_rig_tiles import tiles


def merged(field):
    """One table out of the topics' own; a key that two topics claim is an error."""
    out = {}
    for topic, module in topics().items():
        for key, value in getattr(module, field, {}).items():
            if key in out:
                raise ValueError(f"{topic}: {field} already has {key}")
            out[key] = value
    return out


BLOCK_RIGS = merged("BLOCKS")


def _shapes():
    """The shipped rigs, topic by topic."""
    out = {}
    for topic, module in topics().items():
        names = {*getattr(module, "BLOCKS", {}).values(), *getattr(module, "LOOSE", ())}
        if names:
            out[topic] = {name: module.RIGS[name]() for name in sorted(names)}
    return out


def rig_block_tiles():
    """The tiles the shipped rigs use."""
    used = {t for shapes in _shapes().values() for rig in shapes.values() for g in rig["groups"] for s in g["solids"] for t in s["tex"].values()}
    return {name: image for name, image in tiles().items() if name in used}


def with_rigs(table):
    """The block table with the rig of each machine that has one."""
    return {name: {**entry, "rig": BLOCK_RIGS[name.removeprefix("base:")]} if name.removeprefix("base:") in BLOCK_RIGS else entry
            for name, entry in table.items()}


def write_topics(folder, suffix, texts):
    """One file a topic; the file of a topic that is gone goes too."""
    folder.mkdir(parents=True, exist_ok=True)
    for old in folder.glob(f"*{suffix}"):
        if re.sub(r"\W.*", "", old.name) not in texts:
            old.unlink()
    for topic, text in texts.items():
        (folder / f"{topic}{suffix}").write_text(text, encoding="utf-8")


def write_rigs(out):
    write_topics(out / "models" / "rigs", ".json", {topic: dump(shapes) for topic, shapes in _shapes().items()})
