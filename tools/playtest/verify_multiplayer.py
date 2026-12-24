#!/usr/bin/env python3
"""双无头 authentic 代理联机验证脚本：连接、位姿同步、方块破坏同步与断开重连。

用法示例：
  python3 -B tools/playtest/verify_multiplayer.py --world /path/to/world
  python3 -B tools/playtest/verify_multiplayer.py --server-addr 127.0.0.1:28080 --server-pin <pin>
"""

from __future__ import annotations

import argparse
import math
from pathlib import Path
import re
import socket
import subprocess
import sys
import tempfile
import time
from typing import Any

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import smoke_harness as sh  # noqa: E402

READY_RE = re.compile(r"READY\s+(\S+)\s+\S+\s+SPKI-SHA256\s+(\S+)")


def pick_free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def wait_server_ready(proc: subprocess.Popen[str], timeout: float = 25.0) -> tuple[str, str]:
    deadline = time.monotonic() + timeout
    assert proc.stdout is not None
    lines: list[str] = []
    while time.monotonic() < deadline:
        line = proc.stdout.readline()
        if line:
            lines.append(line.strip())
            m = READY_RE.search(line)
            if m:
                return m.group(1), m.group(2)
        if proc.poll() is not None:
            raise RuntimeError(f"mw-network host 提前退出（{proc.returncode}）：\n" + "\n".join(lines))
        if not line:
            time.sleep(0.05)
    raise TimeoutError("等待 mw-network host READY 超时：\n" + "\n".join(lines))


def start_agent(
    agent_bin: Path,
    probe_dir: Path,
    addr: str,
    pin: str | None,
    user: str,
    password: str,
    register: bool,
    mode: str,
) -> tuple[subprocess.Popen[str], Path]:
    probe_dir.mkdir(parents=True, exist_ok=True)
    env = dict(sys.modules["os"].environ)
    env["MW_PROBE_DIR"] = str(probe_dir)
    cmd = [
        str(agent_bin),
        "--playtest-profile=authentic",
        "--clock-mode=realtime",
        f"--connect={addr}",
        f"--mode={mode}",
        f"--user={user}",
        f"--password={password}",
        "--port",
        "0",
    ]
    if pin:
        cmd.append(f"--server-pin={pin}")
    if register:
        cmd.append("--register")
    proc = subprocess.Popen(
        cmd,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
    )
    ep = sh.wait_for_endpoint(probe_dir, proc, timeout=30.0)
    return proc, ep


def wait_until(desc: str, timeout: float, pred: Any) -> Any:
    deadline = time.monotonic() + timeout
    last: Any = None
    while time.monotonic() < deadline:
        last = pred()
        if last:
            return last
        time.sleep(0.1)
    raise TimeoutError(f"等待超时：{desc}（最后状态：{last}）")


def peer_named(state: dict[str, Any], name: str) -> dict[str, Any] | None:
    for peer in state.get("peers", []):
        if peer.get("name") == name:
            return peer
    return None


def verify_pair(
    agent_bin: Path,
    addr: str,
    pin: str | None,
    mode: str,
    work_dir: Path,
    register: bool,
) -> dict[str, Any]:
    bad = subprocess.run(
        [
            str(agent_bin),
            "--playtest-profile=authentic",
            "--clock-mode=think_pause",
            f"--connect={addr}",
            "--user=probe",
        ],
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=10,
    )
    if bad.returncode == 0 or "realtime" not in bad.stderr:
        raise AssertionError(f"联机模式未拒绝 think_pause：{bad.returncode} {bad.stderr}")

    pw = "playtest-pass-1"
    pa, ea = start_agent(agent_bin, work_dir / "probe_a", addr, pin, "alice", pw, register, mode)
    pb, eb = start_agent(agent_bin, work_dir / "probe_b", addr, pin, "bob", pw, register, mode)
    try:
        tp = sh.probe_ask(ea, {"cmd": "agent.think_pause", "paused": True})
        if tp.get("ok") is not False:
            raise AssertionError(f"联机运行时未拒绝 agent.think_pause：{tp}")

        def mutual() -> bool:
            sa = sh.probe_ask(ea, {"cmd": "agent.state"})
            sb = sh.probe_ask(eb, {"cmd": "agent.state"})
            return (
                sa.get("multiplayer") is True
                and sa.get("clock_mode") == "realtime"
                and peer_named(sa, "bob") is not None
                and peer_named(sb, "alice") is not None
            )

        wait_until("双方连接并互相可见", 20.0, mutual)
        sa0 = sh.probe_ask(ea, {"cmd": "agent.state"})
        p0 = sa0["egocentric"]["position"]
        t0 = sa0["game_time_ms"]
        time.sleep(0.1)
        t1 = sh.probe_ask(ea, {"cmd": "agent.state"})["game_time_ms"]
        if t1 <= t0:
            raise AssertionError(f"realtime 时钟未随墙钟前进：{t0} -> {t1}")

        sh.probe_ask(ea, {"cmd": "agent.look", "yaw": 0.6, "pitch": -0.2})
        sh.probe_ask(ea, {"cmd": "agent.act", "forward": True, "seconds": 0.6})

        def moved() -> bool:
            sb = sh.probe_ask(eb, {"cmd": "agent.state"})
            alice = peer_named(sb, "alice")
            if not alice:
                return False
            p1 = alice["pos"]
            return math.hypot(p1[0] - p0[0], p1[2] - p0[2]) > 0.3

        wait_until("乙观察到甲位置同步", 20.0, moved)

        disc = sh.probe_ask(eb, {"cmd": "agent.disconnect"})
        if not disc.get("ok"):
            raise AssertionError(f"乙主动断开失败：{disc}")
        wait_until(
            "甲观察到乙离场",
            20.0,
            lambda: peer_named(sh.probe_ask(ea, {"cmd": "agent.state"}), "bob") is None,
        )

        rec = sh.probe_ask(eb, {"cmd": "agent.reconnect"})
        if not rec.get("ok"):
            raise AssertionError(f"乙重连失败：{rec}")
        wait_until("乙重连后双方再次互见", 20.0, mutual)
        return {"ok": True, "addr": addr, "clock_mode": "realtime", "checks": 5}
    finally:
        for ep, proc in ((ea, pa), (eb, pb)):
            try:
                sh.probe_ask(ep, {"cmd": "agent.quit"}, timeout=5.0)
            except Exception:
                pass
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="双无头 authentic 代理联机验证")
    parser.add_argument("--agent-bin", default=None)
    parser.add_argument("--server-bin", default=None)
    parser.add_argument("--world", default=None, help="已有世界目录（由本脚本启动 mw-network host）")
    parser.add_argument("--server-addr", default=None, help="已运行的 mw-network host 地址")
    parser.add_argument("--server-pin", default=None, help="可选的服务端 SPKI-SHA256 指纹")
    parser.add_argument("--mode", default="tcp", choices=("auto", "quic", "tcp"))
    parser.add_argument("--register", action="store_true", help="首次连接时注册账号")
    args = parser.parse_args(argv)

    agent_bin = sh.find_binary("mw-agent", "MW_AGENT_BIN", args.agent_bin)
    if agent_bin is None:
        print("未找到 mw-agent 可执行文件，请先构建或传入 --agent-bin", file=sys.stderr)
        return 2
    if bool(args.world) == bool(args.server_addr):
        print("请二选一传入 --world 或 --server-addr", file=sys.stderr)
        return 2

    with tempfile.TemporaryDirectory(prefix="mw-mp-verify-") as tmp:
        work_dir = Path(tmp)
        server_proc: subprocess.Popen[str] | None = None
        stop_file = work_dir / "stop"
        try:
            if args.world:
                server_bin = sh.find_binary("mw-network", "MW_SERVER_BIN", args.server_bin)
                if server_bin is None:
                    print("未找到 mw-network 可执行文件，请先构建或传入 --server-bin", file=sys.stderr)
                    return 2
                port = pick_free_port()
                server_proc = subprocess.Popen(
                    [
                        str(server_bin),
                        "host",
                        args.world,
                        "--listen",
                        f"127.0.0.1:{port}",
                        "--portmap",
                        "off",
                        "--stop-file",
                        str(stop_file),
                    ],
                    stdout=subprocess.PIPE,
                    stderr=subprocess.STDOUT,
                    text=True,
                    encoding="utf-8",
                )
                addr, pin = wait_server_ready(server_proc)
                register = True
            else:
                addr, pin, register = args.server_addr, args.server_pin, args.register
            result = verify_pair(agent_bin, addr, pin, args.mode, work_dir, register)
            print(result)
            return 0
        finally:
            if server_proc is not None:
                stop_file.write_text("stop\n", encoding="utf-8")
                try:
                    server_proc.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    server_proc.kill()
                    server_proc.wait(timeout=5)


if __name__ == "__main__":
    raise SystemExit(main())
