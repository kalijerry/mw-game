"""The machine rigs by topic, found by file name. Needs nothing but the standard library.

Every `pack_rigs_<topic>.py` is on its own: nothing here lists them, so a new topic is one new file.
Besides `RIGS` (name to maker) a topic may say

- `BLOCKS`: block name to rig name, for machines that stand where they are placed;
- `LOOSE`: rigs that client code places itself, such as the moving parts of a finished structure;
- `CELLS`: how a machine's cells follow from its rig. `"box"` (the default) takes the whole box,
  `"shape"` only what the still body fills, `"spun"` also the drums that turn in place, and `None`
  leaves the cells to the module that registers the block;
- `GAPS`: for `"box"`, rig name to the cells that stay free, counted from west, bottom, north.

Project files under `art/` replace a rig of the same name, or add new ones (see `rig_art`).

A topic without `BLOCKS` and `LOOSE` holds samples and parts for others; the pack leaves it out."""
import importlib
import re
from pathlib import Path
from types import SimpleNamespace


def topics():
    """Every `pack_rigs_<topic>.py` by topic. 按文件名找，新加一组机器造型只要加一个文件。"""
    names = sorted(path.stem for path in Path(__file__).resolve().parent.glob("pack_rigs_*.py"))
    modules = {name.removeprefix("pack_rigs_"): importlib.import_module(name) for name in names}
    import rig_art  # 放在里面：`rig_art` 要用 `gen_bodies_extent`，后者不该反过来依赖主题

    return rig_art.apply({topic: _copy(module) for topic, module in modules.items()})


def _copy(module):
    """主题的副本：`art/` 顶替造型时不改到已导入的模块。"""
    fields = {k: getattr(module, k) for k in ("BLOCKS", "LOOSE", "CELLS", "GAPS", "ICONS") if hasattr(module, k)}
    return SimpleNamespace(RIGS=dict(module.RIGS), **fields)


def write_topics(folder, suffix, texts):
    """One file a topic; the file of a topic that is gone goes too."""
    folder.mkdir(parents=True, exist_ok=True)
    for old in folder.glob(f"*{suffix}"):
        if re.sub(r"\W.*", "", old.name) not in texts:
            old.unlink()
    for topic, text in texts.items():
        (folder / f"{topic}{suffix}").write_text(text, encoding="utf-8")
