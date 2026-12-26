"""真实玩家试玩运行编排器：独占进程生命周期、双角色 MCP 与 CLI 入口。"""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import subprocess
from typing import Any, Callable, Sequence

if __package__:
    from .observe import (
        ObservationTracker, attribute_gap, build_compact_observation,
        diff_ui_tree, flatten_ui,
    )
    from .schema import (
        DEFAULT_MAX_OBS_BYTES, DEFAULT_MAX_SCREENSHOTS, DEFAULT_MAX_SHOT_EDGE,
        RunLimits, check_budget, effective_clock_mode, limits_from_mission,
        load_mission, load_persona, normalize_clock_mode, validate_mission,
        validate_persona,
    )
else:
    from observe import (
        ObservationTracker, attribute_gap, build_compact_observation,
        diff_ui_tree, flatten_ui,
    )
    from schema import (
        DEFAULT_MAX_OBS_BYTES, DEFAULT_MAX_SCREENSHOTS, DEFAULT_MAX_SHOT_EDGE,
        RunLimits, check_budget, effective_clock_mode, limits_from_mission,
        load_mission, load_persona, normalize_clock_mode, validate_mission,
        validate_persona,
    )

SPLIT_MCP_ROLES = ("player", "oracle")

__all__ = [
    "DEFAULT_MAX_OBS_BYTES", "DEFAULT_MAX_SCREENSHOTS", "DEFAULT_MAX_SHOT_EDGE",
    "SPLIT_MCP_ROLES", "ObservationTracker", "PlaytestOrchestrator", "RunLimits",
    "attribute_gap", "build_agent_command", "build_compact_observation", "build_game_command",
    "build_mcp_command", "check_budget", "diff_ui_tree", "effective_clock_mode", "flatten_ui",
    "limits_from_mission", "load_mission", "load_persona", "main",
    "normalize_clock_mode", "validate_mission", "validate_persona",
]


def build_game_command(
    game_bin: str,
    mission: dict[str, Any],
    *,
    port: int,
    clock_mode: str | None = None,
) -> list[str]:
    """构造游戏实例启动参数，锁定 profile 与实际生效时钟。"""
    mode = effective_clock_mode(mission, clock_mode)
    cmd = [
        game_bin, "--playtest",
        f"--playtest-profile={mission.get('profile', 'authentic')}",
        f"--clock-mode={mode}", f"--probe-port={port}",
    ]
    if mission.get("seed") is not None:
        cmd.append(f"--seed={mission['seed']}")
    return cmd


def build_agent_command(bin_path: str, port: int, mission: dict[str, Any]) -> list[str]:
    """构造无头代理启动参数（不传 --playtest 或 --probe-port）。"""
    cmd = [bin_path, "--port", str(port)]
    packs = mission.get("packs")
    if isinstance(packs, str) and packs.strip():
        cmd.extend(["--packs", packs.strip().lower()])
    if mission.get("trial"):
        cmd.append("--trial")
    return cmd


def build_mcp_command(mcp_bin: str, role: str, *, port: int, max_shot_edge: int) -> list[str]:
    """构造按角色隔离的 MCP 连接命令，仅允许 player 与 oracle 分连。"""
    if role not in SPLIT_MCP_ROLES:
        raise ValueError(f"分连 MCP 仅允许 {SPLIT_MCP_ROLES}，收到：{role!r}")
    return [mcp_bin, f"--mcp-role={role}", f"--probe-port={port}", f"--max-shot-edge={max_shot_edge}"]


class PlaytestOrchestrator:
    """独占管理游戏实例与 player/oracle 双路 MCP 桥进程生命周期。"""

    def __init__(
        self,
        *,
        game_bin: str,
        mcp_bin: str,
        mission: dict[str, Any],
        port: int,
        limits: RunLimits | None = None,
        clock_mode: str | None = None,
        popen: Callable[..., Any] = subprocess.Popen,
        stop_timeout_secs: float = 5.0,
    ) -> None:
        self.game_bin = game_bin
        self.mcp_bin = mcp_bin
        self.mission = validate_mission(mission)
        self.port = port
        self.clock_mode = effective_clock_mode(self.mission, clock_mode)
        self.limits = limits or limits_from_mission(self.mission)
        self._popen = popen
        self._stop_timeout = stop_timeout_secs
        self.game_proc: Any = None
        self.player_proc: Any = None
        self.oracle_proc: Any = None

    def start(self) -> None:
        """按游戏 -> player -> oracle 顺序拉起；任一步失败立即清理。"""
        if self.game_proc is not None:
            raise RuntimeError("试玩会话已启动")
        try:
            self.game_proc = self._popen(
                build_game_command(self.game_bin, self.mission, port=self.port, clock_mode=self.clock_mode)
            )
            self.player_proc = self._popen(
                build_mcp_command(self.mcp_bin, "player", port=self.port, max_shot_edge=self.limits.max_shot_edge)
            )
            self.oracle_proc = self._popen(
                build_mcp_command(self.mcp_bin, "oracle", port=self.port, max_shot_edge=self.limits.max_shot_edge)
            )
        except Exception:
            self.stop()
            raise

    def stop(self) -> None:
        """按 oracle -> player -> game 逆序安全停止，超时升级为强制结束。"""
        for attr in ("oracle_proc", "player_proc", "game_proc"):
            proc = getattr(self, attr)
            setattr(self, attr, None)
            if proc is None:
                continue
            try:
                proc.terminate()
                proc.wait(timeout=self._stop_timeout)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=self._stop_timeout)
            except ProcessLookupError:
                pass

    def __enter__(self) -> PlaytestOrchestrator:
        self.start()
        return self

    def __exit__(self, *_exc: object) -> None:
        self.stop()


def main(argv: Sequence[str] | None = None) -> int:
    """命令行入口：校验剧本/画像并输出有效配置摘要。"""
    parser = argparse.ArgumentParser(description="真实玩家试玩编排器")
    parser.add_argument("--mission", type=Path, required=True, help="任务剧本 JSON 路径")
    parser.add_argument("--persona", type=Path, required=True, help="玩家画像 JSON 路径")
    parser.add_argument("--clock-mode", help="可选覆盖时钟模式（联机/性能任务仍强制 realtime）")
    parser.add_argument("--max-shot-edge", type=int, default=DEFAULT_MAX_SHOT_EDGE)
    parser.add_argument("--max-screenshots", type=int, default=DEFAULT_MAX_SCREENSHOTS)
    parser.add_argument("--max-obs-bytes", type=int, default=DEFAULT_MAX_OBS_BYTES)
    parser.add_argument("--validate-only", action="store_true", help="仅校验并打印配置摘要")
    args = parser.parse_args(argv)
    mission = load_mission(args.mission)
    persona = load_persona(args.persona)
    eff_mode = effective_clock_mode(mission, args.clock_mode)
    limits = limits_from_mission(
        mission, max_shot_edge=args.max_shot_edge,
        max_screenshots=args.max_screenshots, max_obs_bytes=args.max_obs_bytes,
    )
    summary = {
        "mission_id": mission["id"], "persona_id": persona["id"],
        "profile": mission["profile"], "effective_clock_mode": eff_mode,
        "limits": limits.__dict__,
    }
    print(json.dumps(summary, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
