#!/usr/bin/env python3
"""双无头 authentic 代理联机验证脚本：连接、realtime 时钟、位姿同步与断开重连。

方块破坏同步由 Rust 集成测试 `client/agent/tests/remote_multiplayer.rs` 覆盖。
用法：
  python3 -B tools/playtest/verify_multiplayer.py --world /path/to/world
  python3 -B tools/playtest/verify_multiplayer.py --server-addr 127.0.0.1:28080 --server-pin <pin>
"""

from __future__ import annotations

import argparse
import math
import os
from pathlib import Path
import queue
import re
import secrets
import socket
import subprocess
import sys
import tempfile
import threading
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


def start_stdout_reader(proc: subprocess.Popen[str]) -> queue.Queue[str | None]:
    """后台线程持续排空 stdout，避免超时失效或管道缓冲阻塞。"""
    q: queue.Queue[str | None] = queue.Queue()

    def _pump() -> None:
        assert proc.stdout is not None
        try:
            for line in proc.stdout:
                q.put(line)
        finally:
            q.put(None)

    threading.Thread(target=_pump, daemon=True).start()
    return q


def wait_server_ready(
    proc: subprocess.Popen[str],
    out_q: queue.Queue[str | None],
    timeout: float = 25.0,
) -> tuple[str, str]:
    deadline = time.monotonic() + timeout
    lines: list[str] = []
    while time.monotonic() < deadline:
        left = max(0.05, deadline - time.monotonic())
        try:
            line = out_q.get(timeout=min(left, 0.25))
        except queue.Empty:
            if proc.poll() is not None:
                raise RuntimeError(f"mw-network host 提前退出（{proc.returncode}）：\n" + "\n".join(lines))
            continue
        if line is None:
            proc.wait(timeout=5)
            raise RuntimeError(f"mw-network host stdout 已关闭（{proc.returncode}）：\n" + "\n".join(lines))
        lines.append(line.strip())
        if m := READY_RE.search(line):
            return m.group(1), m.group(2)
    raise TimeoutError("等待 mw-network host READY 超时：\n" + "\n".join(lines))


def stop_proc(proc: subprocess.Popen[str], ep: Path | None = None) -> None:
    if ep is not None:
        try:
            sh.probe_ask(ep, {"cmd": "agent.quit"}, timeout=5.0)
        except Exception:
            pass
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait(timeout=5)


def start_agent(
    agent_bin: Path, probe_dir: Path, addr: str, pin: str | None,
    user: str, password: str, register: bool, mode: str,
) -> tuple[subprocess.Popen[str], Path]:
    probe_dir.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ)
    env["MW_PROBE_DIR"] = str(probe_dir)
    cmd = [
        str(agent_bin), "--playtest-profile=authentic", "--clock-mode=realtime",
        f"--connect={addr}", f"--mode={mode}", f"--user={user}", f"--password={password}",
        "--port", "0",
    ]
    if pin:
        cmd.append(f"--server-pin={pin}")
    if register:
        cmd.append("--register")
    proc = subprocess.Popen(
        cmd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8",
    )
    try:
        ep = sh.wait_for_endpoint(probe_dir, proc, timeout=30.0)
    except Exception:
        stop_proc(proc)
        raise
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
    return next((p for p in state.get("peers", []) if p.get("name") == name), None)


def verify_pair(
    agent_bin: Path, addr: str, pin: str | None, mode: str,
    work_dir: Path, register: bool, password: str,
) -> dict[str, Any]:
    bad = subprocess.run(
        [str(agent_bin), "--playtest-profile=authentic", "--clock-mode=think_pause", f"--connect={addr}", "--user=probe"],
        capture_output=True, text=True, encoding="utf-8", timeout=10,
    )
    if bad.returncode == 0 or "realtime" not in bad.stderr:
        raise AssertionError(f"联机模式未拒绝 think_pause：{bad.returncode} {bad.stderr}")

    agents: list[tuple[subprocess.Popen[str], Path]] = []
    try:
        pa, ea = start_agent(agent_bin, work_dir / "probe_a", addr, pin, "alice", password, register, mode)
        agents.append((pa, ea))
        pb, eb = start_agent(agent_bin, work_dir / "probe_b", addr, pin, "bob", password, register, mode)
        agents.append((pb, eb))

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
        p0, t0 = sa0["egocentric"]["position"], sa0["game_time_ms"]
        time.sleep(0.1)
        t1 = sh.probe_ask(ea, {"cmd": "agent.state"})["game_time_ms"]
        if t1 <= t0:
            raise AssertionError(f"realtime 时钟未随墙钟前进：{t0} -> {t1}")

        sh.probe_ask(ea, {"cmd": "agent.look", "yaw": 0.6, "pitch": -0.2})
        sh.probe_ask(ea, {"cmd": "agent.act", "forward": True, "seconds": 0.6})

        def moved() -> bool:
            alice = peer_named(sh.probe_ask(eb, {"cmd": "agent.state"}), "alice")
            return bool(alice and math.hypot(alice["pos"][0] - p0[0], alice["pos"][2] - p0[2]) > 0.3)

        wait_until("乙观察到甲位置同步", 20.0, moved)
        disc = sh.probe_ask(eb, {"cmd": "agent.disconnect"})
        if not disc.get("ok"):
            raise AssertionError(f"乙主动断开失败：{disc}")
        wait_until("甲观察到乙离场", 20.0, lambda: peer_named(sh.probe_ask(ea, {"cmd": "agent.state"}), "bob") is None)
        rec = sh.probe_ask(eb, {"cmd": "agent.reconnect"})
        if not rec.get("ok"):
            raise AssertionError(f"乙重连失败：{rec}")
        wait_until("乙重连后双方再次互见", 20.0, mutual)
        return {"ok": True, "addr": addr, "clock_mode": "realtime", "checks": 5}
    finally:
        for proc, ep in reversed(agents):
            stop_proc(proc, ep)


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

    password = os.environ.get("MW_PLAYTEST_PASSWORD") or secrets.token_urlsafe(16)
    with tempfile.TemporaryDirectory(prefix="mw-mp-verify-") as tmp:
        work_dir, stop_file = Path(tmp), Path(tmp) / "stop"
        server_proc: subprocess.Popen[str] | None = None
        try:
            if args.world:
                server_bin = sh.find_binary("mw-network", "MW_SERVER_BIN", args.server_bin)
                if server_bin is None:
                    print("未找到 mw-network 可执行文件，请先构建或传入 --server-bin", file=sys.stderr)
                    return 2
                port = pick_free_port()
                server_proc = subprocess.Popen(
                    [str(server_bin), "host", args.world, "--listen", f"127.0.0.1:{port}", "--portmap", "off", "--stop-file", str(stop_file)],
                    stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8",
                )
                addr, pin = wait_server_ready(server_proc, start_stdout_reader(server_proc))
                register = True
            else:
                addr, pin, register = args.server_addr, args.server_pin, args.register
            print(verify_pair(agent_bin, addr, pin, args.mode, work_dir, register, password))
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
