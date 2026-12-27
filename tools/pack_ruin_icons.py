"""遗迹拓片、工艺图与三套修复件。原有分片物品沿用原图。"""
import json
import math
from pathlib import Path

from pack_canvas import Canvas
from pack_palette import ramp

THEME = Path(__file__).resolve().parents[1] / "crates/mw-sandbox/data/themes/ruins.json"
STEEL = ramp("#223442", "#456071", "#7495a1", "#a7cbd0", "#e6f4dd")
BRASS = ramp("#522d24", "#99512a", "#c97c32", "#f6b749", "#ffe794")


def theme_keys():
    return {item["key"] for item in json.loads(THEME.read_text(encoding="utf8"))["items"]}


def disc(c, x, y, radius, color):
    angles = [math.pi * i / 12 for i in range(24)]
    c.poly([(x + radius * math.cos(a), y + radius * math.sin(a)) for a in angles], color)


def sheet(size, plan):
    c = Canvas(size)
    r = STEEL if plan else BRASS
    c.poly([(2, 2), (12, 2), (14, 5), (14, 14), (2, 14)], r[0])
    c.rect(2, 2, 13, 13, r[1] if plan else r[4])
    c.rect(2, 1, 13, 3, r[3])
    c.rect(2, 12, 14, 14, r[2])
    if plan:
        disc(c, 7, 7.5, 3.5, r[4])
        disc(c, 7, 7.5, 2.4, r[1])
        c.rect(6, 7, 12, 8, BRASS[4])
        c.rect(11, 4, 12, 11, BRASS[4])
    else:
        for x, y in [(3, 4), (6, 6), (9, 8)]:
            c.rect(x, y, x + 4, y + 1, r[0])
            c.rect(x + 3, y, x + 4, y + 3, r[0])
        c.rect(4, 9, 6, 11, r[1])
    return c.image()


def icons(size):
    drive, relay, pump = (Canvas(size) for _ in range(3))
    for x, y, r in [(6, 9, 5), (11, 5, 3.5)]:
        for inset, color in [(0, STEEL[0]), (0.7, BRASS[3]), (1.8, BRASS[1]), (2.5, STEEL[4])]:
            disc(drive, x, y, r - inset, color)
    relay.rect(2, 2, 14, 14, STEEL[0])
    relay.rect(2, 2, 13, 13, STEEL[2])
    for x in (4, 7, 10):
        relay.rect(x, 1, x + 1, 15, BRASS[4])
    relay.rect(3, 4, 12, 12, STEEL[0])
    for y in (5, 7, 9):
        relay.rect(4, y, 11, y + 1, BRASS[3])
    pump.rect(1, 7, 15, 11, STEEL[1])
    pump.rect(1, 7, 15, 8, STEEL[4])
    pump.rect(7, 3, 9, 8, STEEL[2])
    pump.rect(4, 2, 12, 4, BRASS[3])
    for r, color in [(5, STEEL[0]), (4, STEEL[3]), (3, STEEL[1]), (1.5, BRASS[4])]:
        disc(pump, 8, 9, r, color)
    return {"ruin_trace": sheet(size, False), "ruin_pattern": sheet(size, True),
            "ruin_drive": drive.image(), "ruin_relay": relay.image(), "ruin_pump": pump.image()}
