"""真实玩家试玩全链路冒烟验收：authenticity 门禁、角色隔离、无头闭环与脱敏证据。"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from typing import Any, Callable, Sequence

if __package__:
    from . import report as pt_report
    from .smoke_harness import (
        McpClient, SyntheticProbe, find_binary, probe_ask, wait_for_endpoint,
    )
else:
    import report as pt_report
    from smoke_harness import (
        McpClient, SyntheticProbe, find_binary, probe_ask, wait_for_endpoint,
    )

AUTHENTIC_DENIED = (
    "agent.command", "agent.set_blocks", "agent.spawn_actor",
    "agent.blocks", "agent.find", "agent.actors",
    "agent.drops", "agent.goto", "agent.action",
)
PLAYER_STATIC_ONLY = {"mw_batch"}

__all__ = [
    "AUTHENTIC_DENIED", "PLAYER_STATIC_ONLY", "McpClient", "SyntheticProbe",
    "find_binary", "main", "probe_ask", "run_all", "run_authentic_matrix",
    "run_headless_loop_and_replay", "run_oracle_isolation_and_redaction",
    "wait_for_endpoint",
]


def run_authentic_matrix(agent_bin: Path, mcp_bin: Path) -> dict[str, Any]:
    """验证无头 authentic 拒伪造矩阵与 player 角色隔离（含 mw_batch 递归拦截）。"""
    bad = subprocess.run(
        [str(agent_bin), "--playtest-profile", "authentic", "--creative", "--flat"],
        capture_output=True, text=True, timeout=20,
    )
    assert bad.returncode != 0, "authentic 必须拒绝 --creative"
    with tempfile.TemporaryDirectory(prefix="mw-smoke-auth-") as tmp:
        probe_dir = Path(tmp) / "probe"
        probe_dir.mkdir()
        env = os.environ.copy()
        env["MW_PROBE_DIR"] = str(probe_dir)
        proc = subprocess.Popen(
            [str(agent_bin), "--playtest-profile", "authentic", "--flat", "--seed", "11", "--port", "0"],
            env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True,
        )
        try:
            ep_file = wait_for_endpoint(probe_dir, proc)
            ep = json.loads(ep_file.read_text(encoding="utf-8"))
            assert ep.get("profile") == "authentic" and ep.get("control") is True
            listed = {t["name"] for t in probe_ask(ep_file, {"cmd": "tools"})["tools"]}
            for name in AUTHENTIC_DENIED:
                assert name not in listed, f"authentic tools 仍暴露 {name}"
                assert probe_ask(ep_file, {"cmd": name})["ok"] is False, f"未拒绝 {name}"
            assert probe_ask(ep_file, {"cmd": "agent.look", "at": [1.0, 2.0, 3.0]})["ok"] is False
            state = probe_ask(ep_file, {"cmd": "agent.state"})
            assert state["ok"] is True and "egocentric" in state
            for leaked in ("player", "target", "target_actor"):
                assert leaked not in state, f"agent.state 泄露 {leaked}"
            with McpClient(mcp_bin, "player", probe_dir) as mcp:
                names = {t["name"] for t in mcp.list_tools()}
                assert "mw_batch" in names and "mw_launch" not in names and "mw_logs" not in names
                assert not any(n.startswith("mw_oracle_") for n in names)
                assert "mw_audio_anomalies" not in names
                res_list = {r["uri"] for r in mcp.request("resources/list")["result"]["resources"]}
                assert res_list == {"mw://playtest/missions"}
                assert "error" in mcp.request("resources/read", {"uri": "mw://playtest/shots/manifest"})
                assert mcp.call_tool("mw_logs")["isError"] is True
                assert mcp.call_tool("mw_oracle_events")["isError"] is True
                assert mcp.call_tool("mw_audio_anomalies")["isError"] is True
                batch = mcp.call_tool("mw_batch", {"stop_on_error": False, "steps": [
                    {"tool": "mw_logs"}, {"tool": "mw_launch", "args": {"target": "headless"}},
                    {"tool": "mw_batch", "args": {"steps": [{"tool": "mw_agent_state"}]}},
                    {"tool": "mw_oracle_events"}, {"tool": "mw_audio_anomalies"},
                    {"tool": "mw_agent_command", "args": {"text": "/give dirt 64"}},
                ]})
                body = json.loads(batch["content"][0]["text"])
                assert body["ok"] is False and all(not r["ok"] for r in body["results"])
            probe_ask(ep_file, {"cmd": "agent.quit"})
            proc.wait(timeout=10)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait(timeout=5)
            if proc.stderr:
                proc.stderr.close()
    return {"ok": True, "denied_commands": len(AUTHENTIC_DENIED), "creative_rejected": True}


def run_headless_loop_and_replay(agent_bin: Path) -> dict[str, Any]:
    """验证无头 authentic 闭环与双次运行确定性 JSONL 回放。"""
    with tempfile.TemporaryDirectory(prefix="mw-smoke-loop-") as tmp:
        base = Path(tmp)
        save_dir = base / "world"
        script = [
            {"cmd": "agent.trials"},
            {"cmd": "agent.world", "flat": True, "seed": 17, "creative": False},
            {"cmd": "agent.state"},
            {"cmd": "agent.look", "yaw": 0.35, "pitch": -0.15},
            {"cmd": "agent.act", "forward": True, "seconds": 0.2},
            {"cmd": "agent.wait", "seconds": 0.1},
            {"cmd": "agent.inventory"},
            {"cmd": "agent.events"},
            {"cmd": "agent.save", "dir": str(save_dir)},
            {"cmd": "agent.quit"},
        ]
        script_path = base / "loop.jsonl"
        script_path.write_text("\n".join(json.dumps(s) for s in script) + "\n", encoding="utf-8")
        runs: list[str] = []
        for idx in (1, 2):
            rp = base / f"replay-{idx}.jsonl"
            proc = subprocess.run(
                [str(agent_bin), "--playtest-profile", "authentic", "--flat", "--seed", "17",
                 "--replay-out", str(rp), "--script", str(script_path)],
                capture_output=True, text=True, timeout=30,
            )
            assert proc.returncode == 0, f"回放运行失败：{proc.stderr}"
            replies = [json.loads(l) for l in proc.stdout.splitlines() if l.strip()]
            assert len(replies) == len(script) and all(r.get("ok") is True for r in replies), replies
            content = rp.read_text(encoding="utf-8")
            assert str(Path.home()) not in content and str(save_dir) not in content
            runs.append(content)
        assert runs[0] == runs[1], "两次同输入 authentic 回放内容不一致"
        return {"ok": True, "steps": len(script), "replay_lines": len(runs[0].splitlines())}


def run_oracle_isolation_and_redaction(mcp_bin: Path) -> dict[str, Any]:
    """验证 dev 拒绝、oracle/player 旁路捕获隔离、路径穿越防护与报告脱敏。"""
    tok = "smoke-secret-tok-987654"
    with tempfile.TemporaryDirectory(prefix="mw-smoke-oracle-") as tmp:
        base = Path(tmp)
        dev_dir, auth_dir = base / "dev", base / "auth"
        with SyntheticProbe(dev_dir, "dev", tok), McpClient(mcp_bin, "player", dev_dir) as mcp:
            assert {t["name"] for t in mcp.list_tools()} == PLAYER_STATIC_ONLY
            assert mcp.call_tool("mw_agent_state")["isError"] is True
        with SyntheticProbe(auth_dir, "authentic", tok):
            with McpClient(mcp_bin, "player", auth_dir) as pmcp:
                pnames = {t["name"] for t in pmcp.list_tools()}
                assert "mw_audio_cues" in pnames and "mw_agent_state" in pnames
                assert "mw_audio_anomalies" not in pnames and "mw_oracle_events" not in pnames
                assert pmcp.call_tool("mw_audio_cues")["isError"] is False
                assert pmcp.call_tool("mw_oracle_events")["isError"] is True
            with McpClient(mcp_bin, "oracle", auth_dir) as omcp:
                onames = {t["name"] for t in omcp.list_tools()}
                assert "mw_oracle_events" in onames and "mw_audio_anomalies" in onames
                assert "mw_logs" in onames and "mw_launch" not in onames
                assert "mw_read_report" not in onames and "mw_agent_state" not in onames
                evs = json.loads(omcp.call_tool("mw_oracle_events")["content"][0]["text"])
                assert [e["summary"] for e in evs["events"]] == ["stuck_movement", "black_frame"]
                assert omcp.call_tool("mw_logs")["isError"] is False
                assert omcp.call_tool("mw_report_export", {"path": "../escape.json"})["isError"] is True
    home = str(Path.home())
    rep = pt_report.build_feedback_report(
        mission_id="onboarding", persona_id="novice", profile="authentic",
        clock_mode="think_pause", completed=False,
        summary=f"路径 {home}/saves/w1 令牌 MW_PROBE_TOKEN={tok}",
        findings=[{"category": "soft_lock", "severity": "blocker", "title": "stuck",
                   "summary": f"Bearer {tok}", "evidence_refs": ["frames/0001.png"]}],
        extra_secrets=(tok,),
    )
    dumped = json.dumps(rep, ensure_ascii=False)
    assert home not in dumped and tok not in dumped and "<HOME>" in dumped and "<REDACTED>" in dumped
    return {"ok": True, "oracle_events_captured": 2, "redaction_ok": True}


def run_all(mcp_bin: Path, agent_bin: Path) -> dict[str, Any]:
    """执行全部四项冒烟矩阵并返回结构化报告。"""
    checks: dict[str, Callable[[], dict[str, Any]]] = {
        "authentic_matrix_and_player_isolation": lambda: run_authentic_matrix(agent_bin, mcp_bin),
        "headless_loop_and_replay": lambda: run_headless_loop_and_replay(agent_bin),
        "oracle_isolation_and_redaction": lambda: run_oracle_isolation_and_redaction(mcp_bin),
    }
    results = {name: fn() for name, fn in checks.items()}
    return {"ok": True, "platform": sys.platform, "results": results}


def main(argv: Sequence[str] | None = None) -> int:
    """命令行入口：运行全链路冒烟并写出 JSON 报告。"""
    parser = argparse.ArgumentParser(description="真实玩家试玩全链路冒烟验收")
    parser.add_argument("--mcp-bin", default=None)
    parser.add_argument("--agent-bin", default=None)
    parser.add_argument("--out", type=Path, default=None)
    args = parser.parse_args(argv)
    mcp_bin = find_binary("mw-mcp", "MW_MCP_BIN", args.mcp_bin)
    agent_bin = find_binary("mw-agent", "MW_AGENT_BIN", args.agent_bin)
    if mcp_bin is None or agent_bin is None:
        print(json.dumps({"ok": False, "error": f"缺少二进制：mcp={mcp_bin}, agent={agent_bin}"}))
        return 2
    report = run_all(mcp_bin, agent_bin)
    text = json.dumps(report, ensure_ascii=False, indent=2) + "\n"
    if args.out is not None:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(text, encoding="utf-8")
    print(text, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
