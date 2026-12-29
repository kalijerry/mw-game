"""生成六厅纪念台（`base:realm_trophy_1..6`）的独立方块外观 JSON。

只写 `assets/packs/default/blocks/realm_trophy_N.json`，不修改 `blocks.json` 或 `models/icons.json`。
全部贴图复用项目自有默认包贴图，六座台座各自采用对应矿厅的岩色、发光色与顶部造型。
"""
import json
from pathlib import Path

PACK = Path(__file__).resolve().parent.parent / "assets/packs/default"

HALLS = [
    (1, "#7ddcc8", "step_obelisk"),
    (2, "#ffe08a", "twin_pillars"),
    (3, "#a68cf4", "diamond_spire"),
    (4, "#ec5a68", "four_posts"),
    (5, "#99b552", "framed_lantern"),
    (6, "#82d2d4", "winged_apex"),
]


def box(lo, hi, faces, glow=False):
    entry = {"from": lo, "to": hi, "faces": faces}
    if glow:
        entry["glow"] = True
    return entry


def crown_boxes(style, stone, frame, gold):
    if style == "step_obelisk":
        return [
            box([3, 10, 3], [13, 12, 13], {"all": frame}),
            box([5, 12, 5], [11, 16, 11], {"all": stone}, glow=True),
        ]
    if style == "twin_pillars":
        return [
            box([2.5, 10, 2.5], [13.5, 12, 13.5], {"all": frame}),
            box([3, 12, 6], [5.5, 15.5, 10], {"all": gold}),
            box([10.5, 12, 6], [13, 15.5, 10], {"all": gold}),
            box([6.5, 12, 6.5], [9.5, 14.5, 9.5], {"all": stone}, glow=True),
        ]
    if style == "diamond_spire":
        return [
            box([3.5, 10, 3.5], [12.5, 11.5, 12.5], {"all": gold}),
            box([4.5, 11.5, 4.5], [11.5, 13.5, 11.5], {"all": stone}, glow=True),
            box([6, 13.5, 6], [10, 16, 10], {"all": stone}, glow=True),
        ]
    if style == "four_posts":
        return [
            box([2, 10, 2], [14, 11.5, 14], {"all": frame}),
            box([2.5, 11.5, 2.5], [4.5, 15, 4.5], {"all": gold}),
            box([11.5, 11.5, 2.5], [13.5, 15, 4.5], {"all": gold}),
            box([2.5, 11.5, 11.5], [4.5, 15, 13.5], {"all": gold}),
            box([11.5, 11.5, 11.5], [13.5, 15, 13.5], {"all": gold}),
            box([5.5, 11.5, 5.5], [10.5, 14.5, 10.5], {"all": stone}, glow=True),
        ]
    if style == "framed_lantern":
        return [
            box([3, 10, 3], [13, 11.5, 13], {"all": frame}),
            box([4.5, 11.5, 4.5], [11.5, 15, 11.5], {"all": stone}, glow=True),
            box([3.5, 15, 3.5], [12.5, 16, 12.5], {"all": gold}),
        ]
    return [
        box([2, 10, 2], [14, 11.5, 14], {"all": frame}),
        box([2, 11.5, 6.5], [4.5, 14.5, 9.5], {"all": gold}),
        box([11.5, 11.5, 6.5], [14, 14.5, 9.5], {"all": gold}),
        box([5, 11.5, 5], [11, 13.5, 11], {"all": stone}, glow=True),
        box([6.5, 13.5, 6.5], [9.5, 16, 9.5], {"all": stone}, glow=True),
    ]


def trophy_entry(n, color, style):
    stone = f"realm_ground_{n}"
    base = "realm_seal_stone"
    frame = "realm_gate_frame"
    gold = "gold_plaque"
    boxes = [
        box([1, 0, 1], [15, 2, 15], {"all": base}),
        box([2.5, 2, 2.5], [13.5, 3.5, 13.5], {"all": frame}),
        box([4, 3.5, 4], [12, 10, 12], {"side": stone, "up": gold, "down": frame}),
        *crown_boxes(style, stone, frame, gold),
    ]
    return {
        f"base:realm_trophy_{n}": {
            "feature": "factory",
            "model": "faces",
            "faces": {"side": stone, "up": gold, "down": base},
            "light": {"level": 4, "color": color},
            "parts": {"boxes": boxes},
        }
    }


def main():
    out = PACK / "blocks"
    out.mkdir(parents=True, exist_ok=True)
    for n, color, style in HALLS:
        path = out / f"realm_trophy_{n}.json"
        text = json.dumps(trophy_entry(n, color, style), indent=2, ensure_ascii=False, sort_keys=True) + "\n"
        path.write_text(text, encoding="utf-8", newline="\n")
        print(f"wrote {path.relative_to(PACK.parent.parent.parent)}")


if __name__ == "__main__":
    main()
