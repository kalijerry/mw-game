"""真实玩家试玩冒烟辅助夹具：可执行文件定位、探针通信、MCP 客户端与合成探针服务。"""

from __future__ import annotations

import json
import os
from pathlib import Path
import socket
import subprocess
import threading
import time
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]
MISSIONS_DIR = REPO_ROOT / "tools" / "playtest" / "missions"


def find_binary(name: str, env_var: str, explicit: str | None = None) -> Path | None:
    """按显式参数、环境变量与常见构建目录查找可执行文件。"""
    suf = ".exe" if os.name == "nt" else ""
    cands: list[Path] = []
    if explicit:
        cands.append(Path(explicit))
    env_val = os.environ.get(env_var)
    if env_val:
        cands.append(Path(env_val))
    cands.extend([
        REPO_ROOT / "target" / "release" / f"{name}{suf}",
        REPO_ROOT / "target" / "debug" / f"{name}{suf}",
        REPO_ROOT / "client" / "target" / "release" / f"{name}{suf}",
        REPO_ROOT / "client" / "target" / "debug" / f"{name}{suf}",
    ])
    for cand in cands:
        if cand.is_file():
            return cand
    return None


def probe_ask(ep_file: Path, req: dict[str, Any], timeout: float = 15.0) -> dict[str, Any]:
    """按 mw-telemetry 协议向探针发送一行 JSON 并读回响应。"""
    ep = json.loads(ep_file.read_text(encoding="utf-8"))
    host, port_s = ep["addr"].rsplit(":", 1)
    payload = dict(req)
    payload["token"] = ep["token"]
    with socket.create_connection((host, int(port_s)), timeout=timeout) as sock:
        sock.settimeout(timeout)
        sock.sendall((json.dumps(payload) + "\n").encode("utf-8"))
        buf = b""
        while not buf.endswith(b"\n"):
            chunk = sock.recv(65536)
            if not chunk:
                break
            buf += chunk
    return json.loads(buf.decode("utf-8"))


def wait_for_endpoint(probe_dir: Path, proc: subprocess.Popen[Any], timeout: float = 20.0) -> Path:
    """等待探针写出 endpoint.json。"""
    ep_file = probe_dir / "endpoint.json"
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if ep_file.is_file():
            try:
                ep = json.loads(ep_file.read_text(encoding="utf-8"))
                if "addr" in ep and "token" in ep:
                    return ep_file
            except json.JSONDecodeError:
                pass
        if proc.poll() is not None:
            err = proc.stderr.read() if proc.stderr else ""
            raise RuntimeError(f"探针进程提前退出（{proc.returncode}）：{err}")
        time.sleep(0.05)
    raise TimeoutError(f"等待 {ep_file} 超时")


class McpClient:
    """轻量 stdio JSON-RPC 客户端，用于真实驱动 mw-mcp。"""

    def __init__(self, mcp_bin: Path, role: str, probe_dir: Path) -> None:
        env = os.environ.copy()
        env["MW_PROBE_DIR"] = str(probe_dir)
        env["MW_MISSIONS_DIR"] = str(MISSIONS_DIR)
        self.proc = subprocess.Popen(
            [str(mcp_bin), f"--mcp-role={role}"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            text=True, encoding="utf-8", env=env,
        )
        self._id = 0

    def __enter__(self) -> McpClient:
        self.request("initialize", {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "playtest-smoke", "version": "1"},
        })
        self.notify("notifications/initialized")
        return self

    def __exit__(self, *_exc: object) -> None:
        if self.proc.stdin:
            try:
                self.proc.stdin.close()
            except OSError:
                pass
        try:
            self.proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait(timeout=5)
        for pipe in (self.proc.stdout, self.proc.stderr):
            if pipe:
                try:
                    pipe.close()
                except OSError:
                    pass

    def notify(self, method: str, params: dict[str, Any] | None = None) -> None:
        assert self.proc.stdin is not None
        msg = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            msg["params"] = params
        self.proc.stdin.write(json.dumps(msg) + "\n")
        self.proc.stdin.flush()

    def request(self, method: str, params: dict[str, Any] | None = None) -> dict[str, Any]:
        assert self.proc.stdin is not None and self.proc.stdout is not None
        self._id += 1
        req_id = self._id
        msg: dict[str, Any] = {"jsonrpc": "2.0", "id": req_id, "method": method}
        if params is not None:
            msg["params"] = params
        self.proc.stdin.write(json.dumps(msg) + "\n")
        self.proc.stdin.flush()
        while True:
            line = self.proc.stdout.readline()
            if not line:
                err = self.proc.stderr.read() if self.proc.stderr else ""
                raise RuntimeError(f"mw-mcp 意外结束：{err}")
            reply = json.loads(line)
            if reply.get("id") == req_id:
                return reply

    def list_tools(self) -> list[dict[str, Any]]:
        return self.request("tools/list")["result"]["tools"]

    def call_tool(self, name: str, args: dict[str, Any] | None = None) -> dict[str, Any]:
        return self.request("tools/call", {"name": name, "arguments": args or {}})["result"]


class SyntheticProbe:
    """合成回环探针服务，用于验证角色隔离与旁路预言机捕获/脱敏。"""

    def __init__(self, probe_dir: Path, profile: str, token: str) -> None:
        self.probe_dir = probe_dir
        self.profile = profile
        self.token = token
        self.probe_dir.mkdir(parents=True, exist_ok=True)
        self._sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self._sock.bind(("127.0.0.1", 0))
        self._sock.listen(16)
        self._sock.settimeout(0.2)
        host, port = self._sock.getsockname()
        self.addr = f"{host}:{port}"
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._serve, daemon=True)
        (probe_dir / "endpoint.json").write_text(
            json.dumps({
                "addr": self.addr, "token": self.token, "kind": "desktop",
                "pid": os.getpid(), "control": True, "profile": self.profile,
            }),
            encoding="utf-8",
        )

    def __enter__(self) -> SyntheticProbe:
        self._thread.start()
        return self

    def __exit__(self, *_exc: object) -> None:
        self._stop.set()
        self._thread.join(timeout=2)
        self._sock.close()

    def _dispatch(self, req: dict[str, Any]) -> dict[str, Any]:
        if req.get("token") != self.token:
            return {"ok": False, "error": "令牌无效"}
        cmd = req.get("cmd")
        responses = {
            "ping": {"ok": True, "uptime_s": 1.0},
            "tools": {"ok": True, "tools": [
                {"name": "agent.state", "readOnly": True},
                {"name": "agent.command", "readOnly": False},
                {"name": "audio.cues", "readOnly": True},
                {"name": "audio.anomalies", "readOnly": True},
                {"name": "oracle.status", "readOnly": True},
                {"name": "oracle.events", "readOnly": True},
                {"name": "oracle.bundle", "readOnly": False},
            ]},
            "agent.state": {"ok": True, "screen": "playing", "egocentric": {"sim_tick": 4}},
            "audio.cues": {"ok": True, "role": "player", "cues": [{"seq": 1, "cue_id": "step"}]},
            "audio.anomalies": {"ok": True, "role": "oracle", "anomalies": [{"code": "drop_burst"}]},
            "oracle.status": {"ok": True, "events": 2},
            "oracle.events": {"ok": True, "events": [
                {"seq": 1, "kind": "soft_lock", "summary": "stuck_movement"},
                {"seq": 2, "kind": "visual", "summary": "black_frame"},
            ]},
            "logs": {"ok": True, "logs": [{"seq": 1, "level": "error", "msg": "synthetic fail"}]},
            "report": {"ok": True, "summary": "synthetic"},
            "oracle.bundle": {"ok": True, "bundle_dir": "bundles/smoke", "sanitized": True},
        }
        return responses.get(cmd, {"ok": False, "error": f"未知命令：{cmd}"})

    def _serve(self) -> None:
        while not self._stop.is_set():
            try:
                conn, _ = self._sock.accept()
            except socket.timeout:
                continue
            except OSError:
                break
            with conn:
                conn.settimeout(2)
                buf = b""
                while not buf.endswith(b"\n"):
                    chunk = conn.recv(65536)
                    if not chunk:
                        break
                    buf += chunk
                if not buf:
                    continue
                reply = self._dispatch(json.loads(buf.decode("utf-8")))
                conn.sendall((json.dumps(reply) + "\n").encode("utf-8"))
