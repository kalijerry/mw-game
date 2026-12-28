"""一台设备一轮：真右键摆下、开窗、Shift 点击投料、E 和 Esc 关、潜行右键、左键拆回。"""

from __future__ import annotations

import time
from pathlib import Path

from rig import Player

SPOT = (0, 65, -2)
TOP = (SPOT[0] + 0.5, 65.0, SPOT[2] + 0.5)
MIDDLE = (SPOT[0] + 0.5, 65.4, SPOT[2] + 0.5)
# 进场后固定放在快捷栏前四格、拿来往每个窗口里 Shift 点的料。
FEED = ("log", "iron_ingot", "gravel", "chest")
# 哪台机器都用不上的那样：被 Shift 点击塞进加工设备就是毛病。
JUNK = "chest"
EMPTY_HAND = "9"


def hotbar_key(player: Player, item: str) -> str | None:
    for slot in player.ask("inventory").get("slots", []):
        if slot["item"] == item and slot["slot"] < 9:
            return str(slot["slot"] + 1)
    return None


def texts(widgets: list[dict]) -> list[str]:
    return [w.get("label", "") for w in widgets]


def layout_faults(widgets: list[dict]) -> list[str]:
    """出屏，或两个可点的控件叠在一起。"""
    faults = []
    live = [w for w in widgets if w.get("role") in ("button", "slot")]
    for w in live:
        x, y, width, height = w["rect"]
        if x < 0 or y < 0 or x + width > 1280 or y + height > 800:
            faults.append(f"出屏：{w['label']}")
    for i, a in enumerate(live):
        for b in live[i + 1:]:
            ax, ay, aw, ah = a["rect"]
            bx, by, bw, bh = b["rect"]
            over_x, over_y = min(ax + aw, bx + bw) - max(ax, bx), min(ay + ah, by + bh) - max(ay, by)
            if over_x > 4 and over_y > 4 and a["rect"] != b["rect"]:
                faults.append(f"重叠：{a['label']} / {b['label']}")
    return faults[:8]


def bag_slot(widgets: list[dict], number: int) -> dict | None:
    """窗口里快捷栏第几格；背包界面和机器界面的叫法不一样。"""
    heads = (f"快捷栏 {number}（", f"快捷栏 {number}：", f"背包格 {number}（", f"背包格 {number}：")
    hits = (w for head in heads for w in widgets if w.get("label", "").startswith(head))
    return next(hits, None)


def open_at(player: Player, sneak: bool = False) -> str:
    player.key(EMPTY_HAND, 0.4)
    player.look(MIDDLE)
    player.right_click(sneak)
    return player.screen()


def sweep(player: Player, other: Player, item: str, shots: Path) -> dict:
    row: dict = {"item": item, "faults": []}
    fault = row["faults"].append
    player.chat("/clear")
    for feed in FEED:
        player.chat(f"/give {player.name} {feed} 16")
    player.chat(f"/give {player.name} {item} 1")
    key = hotbar_key(player, item)
    if key is None:
        player.shot(shots / f"{item}-give.png")
        fault("指令给不出这个物品")
        return row
    player.key(key, 0.4)
    player.look(TOP)
    player.right_click()
    player.look(MIDDLE)
    target = player.state().get("target") or {}
    row["placed"] = target.get("block")
    if player.screen() != "playing":
        fault(f"摆放时开出了 {player.screen()}")
        player.key("Escape", 2)
    if target.get("pos") != list(SPOT):
        player.shot(shots / f"{item}-place.png")
        fault(f"右键摆不下，准星下是 {row['placed']}")
        return row
    player.shot(shots / f"{item}-world.png")
    row["screen"] = open_at(player)
    if row["screen"] == "playing":
        # 右键没开窗：留一张图，看屏上有没有说明原因。
        player.shot(shots / f"{item}-noopen.png")
    else:
        sweep_window(player, other, item, shots, row)
    before = player.bag()
    row["sneak_screen"] = open_at(player, sneak=True)
    if row["sneak_screen"] != "playing":
        player.key("e", 2)
    player.key(EMPTY_HAND, 0.4)
    player.look(MIDDLE)
    if player.mine() is None:
        fault("空手 25 秒拆不掉")
    time.sleep(2.5)
    dropped = {d["item"]: d["count"] for d in player.ask("drops", radius=6).get("drops", [])}
    row["dropped"] = dropped
    if dropped.get(item, 0) + player.bag().get(item, 0) <= before.get(item, 0):
        player.shot(shots / f"{item}-broken.png")
        fault(f"拆掉以后拿不回原物，地上掉的是 {dropped or '空'}")
    collect(player)
    return row


def collect(player: Player) -> None:
    """走过去把掉的东西捡起来，再回到原位，免得下一样被挡住。"""
    player.look((SPOT[0] + 0.5, 66.6, SPOT[2] + 0.5))
    player.xdo("keydown", "w")
    time.sleep(0.6)
    player.xdo("keyup", "w")
    time.sleep(2)
    player.chat(f"/tp {player.name} 0.5 65 0.5")


def sweep_window(player: Player, other: Player, item: str, shots: Path, row: dict) -> None:
    fault = row["faults"].append
    player.shot(shots / f"{item}-open.png")
    widgets = player.widgets()
    row["window"] = [t for t in texts(widgets) if t and not t.startswith(("背包格", "快捷栏"))][:60]
    row["faults"] += layout_faults(widgets)
    moved = {}
    for number in range(1, len(FEED) + 1):
        slot = bag_slot(player.widgets(), number)
        if slot is None:
            break
        before = player.bag()
        x, y, width, height = slot["rect"]
        player.click(x + width / 2, y + height / 2, shift=True)
        time.sleep(1.5)
        after = player.bag()
        moved[slot["label"]] = {k: after.get(k, 0) - v for k, v in before.items() if after.get(k, 0) != v}
    row["shift_click"] = moved
    storage = "整理" in texts(widgets) or item == "workbench"
    if not storage and any(delta.get(JUNK, 0) < 0 for delta in moved.values()):
        fault("用不上的东西（箱子）被 Shift 点击塞进了机器")
    player.shot(shots / f"{item}-fed.png")
    # 第二名玩家同场开同一台，看两边显示是否一致。
    if open_at(other) != "playing":
        other.shot(shots / f"{item}-other.png")
        row["other_window"] = [t for t in texts(other.widgets()) if t and not t.startswith(("背包格", "快捷栏"))][:60]
        other.key("Escape", 2)
    for close in ("e", "Escape"):
        if player.screen() == "playing" and open_at(player) == "playing":
            fault("关掉后再右键打不开")
            break
        player.key(close, 2)
        if player.screen() != "playing":
            fault(f"按 {close} 关不掉，还停在 {player.screen()}")
