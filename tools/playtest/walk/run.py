#!/usr/bin/env python3
"""跑一遍走查：建空岛世界、起服务端、两名玩家进服，逐台开窗试，写报告和截图。

    python3 tools/playtest/walk/run.py --out /tmp/walk [--only chest,furnace]
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from rig import Player, Server, join, make_world
from stations import sweep

# 按空岛任务书出现的先后。要先做研究才能摆的魔法台子、只能拿在手里用的炊具、
# 一右键就传送的界门不在里面。
STATIONS = (
    "workbench chest cobble_maker furnace sieve grain_mill composter wild_hive_field hopper "
    "waterwheel_t0 wind_hub crusher press generator cable generator_t2 sieve_t2 assembler "
    "vault_grinder vault_growth_booster vault_stamper vault_charger vault_hub_core vault_rack "
    "vault_term_craft vault_line_light vault_port_in vault_port_out vault_term_card "
    "vault_assembler vault_port_feed apiary_wood centrifuge_t1 dock_in dock_out"
).split()


def main() -> int:
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--out", type=Path, required=True)
    args.add_argument("--edition", default="空岛版")
    args.add_argument("--rtt", type=int, default=260)
    args.add_argument("--only", help="只查这几样，逗号分隔")
    opts = args.parse_args()
    root, shots = opts.out.resolve(), opts.out.resolve() / "shots"
    if root.exists() and any(root.iterdir()):
        sys.exit(f"{root} 不是空目录")
    shots.mkdir(parents=True)
    alice, bob = Player(root, "alice", 11), Player(root, "bob", 12)
    server = None
    rows: list[dict] = []
    try:
        alice.start()
        world = make_world(alice, opts.edition)
        server = Server(root, world, opts.rtt, [alice.name])
        for player in (alice, bob):
            player.start()
            join(player, server.address)
        alice.chat("/time set 12")
        # 第二个人退开一步，免得两人叠在一起挡准星。
        bob.xdo("keydown", "d")
        bob.ask("frames", n=4)
        bob.xdo("keyup", "d")
        for item in opts.only.split(",") if opts.only else STATIONS:
            try:
                row = sweep(alice, bob, item, shots)
            except (TimeoutError, OSError) as err:
                row = {"item": item, "faults": [f"脚本中断：{err}"]}
            rows.append(row)
            print(item, row.get("screen"), "；".join(row["faults"]) or "ok", flush=True)
            (root / "report.json").write_text(
                json.dumps(rows, ensure_ascii=False, indent=1), encoding="utf-8")
            for player in (alice, bob):
                if player.screen() != "playing":
                    player.key("Escape", 2)
    finally:
        alice.stop()
        bob.stop()
        if server:
            server.stop()
    return 1 if any(row["faults"] for row in rows) else 0


if __name__ == "__main__":
    sys.exit(main())
