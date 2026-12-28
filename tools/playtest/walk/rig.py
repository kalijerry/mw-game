"""走查台：虚拟屏幕上的桌面客户端、独立服务端和弱网转发，输入全走 X 键鼠事件。

没有真实窗口，也不用直接改状态代替点击；探针只用来读界面、背包和截图，
以及像挪鼠标一样转动视角。管理员指令只用来备料和清场。
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from smoke_harness import REPO_ROOT, find_binary, probe_ask  # noqa: E402

PASSWORD = "walk-pass-123"


def need(name: str, env: str) -> str:
    local = REPO_ROOT / "network" / "target" / "release" / name
    found = find_binary(name, env) or (local if local.is_file() else None)
    if found is None:
        sys.exit(f"找不到 {name}，先按 tools/playtest/walk/README.md 编译，或设 {env}")
    return str(found)


class Player:
    """一个客户端：自己的虚拟屏幕、存档目录和探针目录。"""

    def __init__(self, root: Path, name: str, display: int) -> None:
        self.name, self.dir, self.display = name, root / name, f":{display}"
        (self.dir / "probe").mkdir(parents=True, exist_ok=True)
        (self.dir / "save").mkdir(exist_ok=True)
        self.procs: list[subprocess.Popen] = []

    def start(self) -> None:
        endpoint = self.dir / "probe" / "endpoint.json"
        endpoint.unlink(missing_ok=True)
        quiet = {"stdout": subprocess.DEVNULL, "stderr": subprocess.STDOUT}
        screen = ["Xvfb", self.display, "-screen", "0", "1280x800x24", "-nolisten", "tcp"]
        self.procs.append(subprocess.Popen(screen, **quiet))
        time.sleep(1)
        env = dict(os.environ, DISPLAY=self.display, MW_SAVE_DIR=str(self.dir / "save"),
                   MW_PROBE_DIR=str(self.dir / "probe"))
        env.setdefault("VK_ICD_FILENAMES", "/usr/share/vulkan/icd.d/lvp_icd.json")
        with (self.dir / "log").open("w") as log:
            game = subprocess.Popen([need("mw-game", "MW_GAME_BIN"), "--agent"], cwd=REPO_ROOT,
                                    env=env, stdout=log, stderr=subprocess.STDOUT)
        self.procs.append(game)
        self.wait(endpoint.is_file, 60, "客户端没有开放探针")
        self.wait(lambda: self.xdo("search", "--name", "mw").strip() != "", 60, "没有窗口")
        time.sleep(3)
        # 没有窗口管理器，要自己把键盘焦点给游戏窗口。
        self.xdo("windowfocus", "--sync", self.xdo("search", "--name", "mw").split()[0])

    def stop(self) -> None:
        for proc in reversed(self.procs):
            proc.terminate()
        for proc in self.procs:
            proc.wait(timeout=20)

    def wait(self, done, seconds: float, why: str) -> None:
        end = time.monotonic() + seconds
        while not done():
            if time.monotonic() > end:
                raise TimeoutError(f"{self.name}：{why}")
            time.sleep(0.3)

    # ---- 读 ----
    def ask(self, cmd: str, **args) -> dict:
        return probe_ask(self.dir / "probe" / "endpoint.json", {"cmd": f"agent.{cmd}", **args}, 40)

    def state(self) -> dict:
        return self.ask("state")

    def screen(self) -> str:
        return self.state().get("screen", "")

    def widgets(self) -> list[dict]:
        found: list[dict] = []

        def visit(node) -> None:
            if isinstance(node, dict):
                if "rect" in node:
                    found.append(node)
                for value in node.values():
                    visit(value)
            elif isinstance(node, list):
                for value in node:
                    visit(value)

        visit(self.ask("ui"))
        return found

    def bag(self) -> dict[str, int]:
        total: dict[str, int] = {}
        for slot in self.ask("inventory").get("slots", []):
            total[slot["item"]] = total.get(slot["item"], 0) + slot["count"]
        return total

    def shot(self, path: Path) -> None:
        self.ask("screenshot", path=str(path))

    # ---- 写：一律是 X 键鼠事件 ----
    def xdo(self, *args: str) -> str:
        env = dict(os.environ, DISPLAY=self.display)
        out = subprocess.run(["xdotool", *args], env=env, capture_output=True, text=True)
        return out.stdout

    def key(self, key: str, settle: float = 1.0) -> None:
        self.xdo("key", key)
        time.sleep(settle)

    def click(self, x: float, y: float, button: int = 1, shift: bool = False) -> None:
        if shift:
            self.xdo("keydown", "Shift_L")
        self.xdo("mousemove", str(int(x)), str(int(y)), "click", str(button))
        time.sleep(0.8)
        if shift:
            self.xdo("keyup", "Shift_L")

    def press(self, label: str) -> bool:
        """按界面上的文字点一个控件，先找完全相同的。"""
        all_ = self.widgets()
        hits = [w for w in all_ if w.get("label") == label]
        hits = hits or [w for w in all_ if label in w.get("label", "")]
        if not hits:
            return False
        x, y, w, h = hits[0]["rect"]
        self.click(x + w / 2, y + h / 2)
        return True

    def look(self, at: tuple[float, float, float]) -> None:
        self.ask("look", at=list(at))
        time.sleep(0.6)

    def right_click(self, sneak: bool = False) -> None:
        if sneak:
            self.xdo("keydown", "Shift_L")
            time.sleep(0.5)
        self.xdo("click", "3")
        time.sleep(2.0)
        if sneak:
            self.xdo("keyup", "Shift_L")

    def mine(self, limit: float = 25.0) -> str | None:
        """按住左键直到准星下的方块没了，返回原来那块的名字。"""
        target = self.state().get("target")
        if not target:
            return None
        self.xdo("mousedown", "1")
        end = time.monotonic() + limit
        try:
            while time.monotonic() < end:
                time.sleep(0.5)
                now = self.state().get("target")
                if not now or now["pos"] != target["pos"]:
                    return target["block"]
        finally:
            self.xdo("mouseup", "1")
        return None

    def chat(self, line: str) -> None:
        self.key("t", 1.5)
        self.xdo("type", line)
        time.sleep(0.5)
        self.key("Return", 2.0)


class Server:
    """独立服务端，前面夹一层弱网转发。"""

    def __init__(self, root: Path, world: Path, rtt_ms: int, admins: list[str]) -> None:
        net = need("mw-network", "MW_NETWORK_BIN")
        line = need("examples/weak_line", "MW_WEAK_LINE_BIN")
        copy = root / "server-world"
        shutil.copytree(world, copy)
        port = 28000 + os.getpid() % 900
        args = [net, "host", str(copy), "--listen", f"127.0.0.1:{port}", "--portmap", "off"]
        for name in admins:
            args += ["--admin", name]
        self.log = root / "server.log"
        with self.log.open("w") as log:
            host = subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT)
        self.procs = [host]
        time.sleep(5)
        proxy = subprocess.Popen([line, f"127.0.0.1:{port}", str(rtt_ms)],
                                 stdout=subprocess.PIPE, text=True)
        self.procs.append(proxy)
        self.address = proxy.stdout.readline().strip()
        if host.poll() is not None or not self.address:
            raise RuntimeError(f"服务端没起来：{self.log.read_text(encoding='utf-8')}")

    def stop(self) -> None:
        for proc in reversed(self.procs):
            proc.terminate()
        for proc in self.procs:
            proc.wait(timeout=30)


def make_world(player: Player, edition: str) -> Path:
    """在新建世界页上点出一个世界，退出后返回它的目录。"""
    player.press("新建世界")
    player.press(edition)
    player.press("创建世界")
    player.wait(lambda: player.screen() == "playing", 180, "进不了新世界")
    player.ask("quit")
    player.procs[-1].wait(timeout=60)
    player.procs[0].terminate()
    player.procs[0].wait(timeout=20)
    player.procs.clear()
    return next((player.dir / "save" / "worlds").iterdir())


def join(player: Player, address: str) -> None:
    """在联机页填地址和账号并注册进服。"""
    player.press("多人联机")
    fields = {245: address, 343: player.name, 392: PASSWORD}
    for y, text in fields.items():
        player.click(640, y)
        player.xdo("key", "End")
        player.xdo("key", "--repeat", "70", "--delay", "5", "BackSpace")
        player.xdo("type", text)
        time.sleep(0.5)
    player.press("注册")
    player.wait(lambda: player.screen() == "playing", 120, f"进不了服务器 {json.dumps(address)}")
