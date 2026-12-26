"""试玩任务剧本、玩家画像、时钟模式与预算校验（对齐 mw-playtest 契约）。"""

from __future__ import annotations

from dataclasses import dataclass
import json
from pathlib import Path, PurePosixPath
from typing import Any

VALID_PROFILES = ("authentic", "dev")
VALID_CLOCK_MODES = ("realtime", "think_pause")
VALID_PACKS = ("default", "sandbox")
DEFAULT_MAX_SHOT_EDGE = 1280
DEFAULT_MAX_SCREENSHOTS = 24
DEFAULT_MAX_OBS_BYTES = 16 * 1024
DEFAULT_BUDGET = {
    "max_input_tokens": 200_000,
    "max_output_tokens": 32_000,
    "max_steps": 200,
    "max_elapsed_secs": 600,
}
MISSION_KEYS = {
    "id", "title", "goal", "profile", "clock_mode", "multiplayer",
    "perf_sensitive", "seed", "packs", "trial", "budget", "checkpoints",
    "success_criteria",
}
PERSONA_KEYS = {
    "id", "name", "experience_level", "play_style",
    "prefers_audio_cues", "prefers_keyboard_only", "focus_areas",
}
BUDGET_KEYS = set(DEFAULT_BUDGET)


@dataclass(frozen=True)
class RunLimits:
    """单次试玩会话的硬上限配置。"""

    max_steps: int = 200
    max_screenshots: int = DEFAULT_MAX_SCREENSHOTS
    max_elapsed_secs: float = 600.0
    max_obs_bytes: int = DEFAULT_MAX_OBS_BYTES
    max_input_tokens: int = 200_000
    max_output_tokens: int = 32_000
    max_shot_edge: int = DEFAULT_MAX_SHOT_EDGE


def is_int(value: Any) -> bool:
    """排除 bool 的整数判定。"""
    return isinstance(value, int) and not isinstance(value, bool)


def normalize_clock_mode(raw: str) -> str:
    """归一化时钟模式名，兼容 think-pause 与 think_pause。"""
    norm = raw.strip().lower().replace("-", "_")
    if norm not in VALID_CLOCK_MODES:
        raise ValueError(f"无效的 clock_mode：{raw!r}")
    return norm


def safe_rel_path(raw: str) -> str:
    """校验并规范化安全的相对证据路径，拒绝绝对路径与目录穿越。"""
    norm = raw.replace("\\", "/")
    path = PurePosixPath(norm)
    if not norm or path.is_absolute() or ".." in path.parts or (len(norm) >= 2 and norm[1] == ":"):
        raise ValueError(f"证据路径必须为安全的相对路径：{raw!r}")
    return path.as_posix()


def _require_str(data: dict[str, Any], key: str, label: str) -> str:
    value = data.get(key)
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f"{label} 缺少非空字符串字段：{key}")
    return value


def _require_str_list(value: Any, key: str, label: str) -> list[str]:
    if not isinstance(value, list) or not all(isinstance(item, str) for item in value):
        raise ValueError(f"{label} 字段 {key} 必须为字符串数组")
    return value


def validate_mission(data: dict[str, Any]) -> dict[str, Any]:
    """按 mw-playtest MissionSpec 契约校验剧本数据。"""
    if not isinstance(data, dict):
        raise ValueError("剧本必须为 JSON 对象")
    unknown = set(data) - MISSION_KEYS
    if unknown:
        raise ValueError(f"剧本包含未定义字段：{sorted(unknown)}")
    for key in ("id", "title", "goal"):
        _require_str(data, key, "剧本")
    profile = data.get("profile", "authentic")
    if profile not in VALID_PROFILES:
        raise ValueError(f"无效的 profile：{profile!r}")
    clock_mode = normalize_clock_mode(str(data.get("clock_mode", "realtime")))
    for key in ("multiplayer", "perf_sensitive"):
        if not isinstance(data.get(key, False), bool):
            raise ValueError(f"剧本字段 {key} 必须为布尔值")
    multiplayer = bool(data.get("multiplayer", False))
    perf_sensitive = bool(data.get("perf_sensitive", False))
    if clock_mode == "think_pause" and (multiplayer or perf_sensitive):
        reasons = []
        if multiplayer:
            reasons.append("multiplayer=true")
        if perf_sensitive:
            reasons.append("perf_sensitive=true")
        raise ValueError(
            f"剧本禁止在 {' / '.join(reasons)} 时声明 clock_mode='think_pause'，请改用 'realtime'"
        )
    seed = data.get("seed")
    if seed is not None and (not is_int(seed) or seed < 0):
        raise ValueError("剧本字段 seed 必须为非负整数或 null")
    packs = data.get("packs")
    if packs is not None:
        if not isinstance(packs, str) or packs.strip().lower() not in VALID_PACKS:
            raise ValueError(f"剧本字段 packs 仅允许 {VALID_PACKS} 或 null，收到：{packs!r}")
        packs = packs.strip().lower()
    trial = data.get("trial", False)
    if not isinstance(trial, bool):
        raise ValueError("剧本字段 trial 必须为布尔值")
    budget_raw = data.get("budget", DEFAULT_BUDGET)
    if not isinstance(budget_raw, dict):
        raise ValueError("剧本字段 budget 必须为对象")
    extra_budget = set(budget_raw) - BUDGET_KEYS
    if extra_budget:
        raise ValueError(f"budget 包含未定义字段：{sorted(extra_budget)}")
    budget = dict(DEFAULT_BUDGET)
    budget.update(budget_raw)
    for key, val in budget.items():
        if not is_int(val) or val <= 0:
            raise ValueError(f"budget.{key} 必须为正整数")
    checkpoints = _require_str_list(data.get("checkpoints", []), "checkpoints", "剧本")
    criteria = _require_str_list(data.get("success_criteria", []), "success_criteria", "剧本")
    return {
        "id": data["id"],
        "title": data["title"],
        "goal": data["goal"],
        "profile": profile,
        "clock_mode": clock_mode,
        "multiplayer": multiplayer,
        "perf_sensitive": perf_sensitive,
        "seed": seed,
        "packs": packs,
        "trial": trial,
        "budget": budget,
        "checkpoints": checkpoints,
        "success_criteria": criteria,
    }


def validate_persona(data: dict[str, Any]) -> dict[str, Any]:
    """按 mw-playtest PersonaSpec 契约校验玩家画像数据。"""
    if not isinstance(data, dict):
        raise ValueError("画像必须为 JSON 对象")
    unknown = set(data) - PERSONA_KEYS
    if unknown:
        raise ValueError(f"画像包含未定义字段：{sorted(unknown)}")
    for key in ("id", "name", "experience_level", "play_style"):
        _require_str(data, key, "画像")
    for key in ("prefers_audio_cues", "prefers_keyboard_only"):
        if not isinstance(data.get(key, False), bool):
            raise ValueError(f"画像字段 {key} 必须为布尔值")
    focus = _require_str_list(data.get("focus_areas", []), "focus_areas", "画像")
    return {
        "id": data["id"],
        "name": data["name"],
        "experience_level": data["experience_level"],
        "play_style": data["play_style"],
        "prefers_audio_cues": bool(data.get("prefers_audio_cues", False)),
        "prefers_keyboard_only": bool(data.get("prefers_keyboard_only", False)),
        "focus_areas": focus,
    }


def load_mission(path: Path) -> dict[str, Any]:
    """读取并校验任务剧本 JSON 文件。"""
    return validate_mission(json.loads(path.read_text(encoding="utf-8")))


def load_persona(path: Path) -> dict[str, Any]:
    """读取并校验玩家画像 JSON 文件。"""
    return validate_persona(json.loads(path.read_text(encoding="utf-8")))


def effective_clock_mode(mission: dict[str, Any], override: str | None = None) -> str:
    """联机与性能敏感任务强制 realtime，单机才允许 think_pause。"""
    desired = normalize_clock_mode(
        override if override is not None else mission.get("clock_mode", "realtime")
    )
    if mission.get("multiplayer") or mission.get("perf_sensitive"):
        return "realtime"
    return desired


def limits_from_mission(mission: dict[str, Any], **overrides: Any) -> RunLimits:
    """从剧本 budget 与可选覆盖项构建运行硬上限。"""
    budget = mission.get("budget", DEFAULT_BUDGET)
    values: dict[str, Any] = {
        "max_steps": int(budget.get("max_steps", DEFAULT_BUDGET["max_steps"])),
        "max_elapsed_secs": float(budget.get("max_elapsed_secs", DEFAULT_BUDGET["max_elapsed_secs"])),
        "max_input_tokens": int(budget.get("max_input_tokens", DEFAULT_BUDGET["max_input_tokens"])),
        "max_output_tokens": int(budget.get("max_output_tokens", DEFAULT_BUDGET["max_output_tokens"])),
    }
    for key, val in overrides.items():
        if val is not None:
            values[key] = val
    return RunLimits(**values)


def check_budget(
    limits: RunLimits,
    *,
    steps: int = 0,
    screenshots: int = 0,
    elapsed_secs: float = 0.0,
    input_tokens: int = 0,
    output_tokens: int = 0,
) -> str | None:
    """命中任一硬上限时返回原因标识，否则返回 None。"""
    if steps >= limits.max_steps:
        return "max_steps"
    if screenshots >= limits.max_screenshots:
        return "max_screenshots"
    if elapsed_secs >= limits.max_elapsed_secs:
        return "max_elapsed_secs"
    if input_tokens >= limits.max_input_tokens:
        return "max_input_tokens"
    if output_tokens >= limits.max_output_tokens:
        return "max_output_tokens"
    return None
