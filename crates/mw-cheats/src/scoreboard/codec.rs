//! 计分板、队伍与 Boss 血条的确定性二进制编解码与校验（`MWSC` v1）。
//!
//! 编码输出固定使用小端序与字典序升序键，末尾附带 IEEE CRC32 校验和；
//! 解码阶段严格拒绝未知魔数/版本、截断、尾部多余字节、校验和不匹配、
//! 乱序或重复键、跨队重复成员、悬空显示槽位、非法触发器授权及越界血条数值。

use super::codec_entities::{decode_bossbars, decode_teams, encode_bossbars, encode_teams};
use super::codec_tags::{read_criterion, write_criterion};
use super::codec_wire::{check_strict_order, crc32, Reader, Writer, FORMAT_VERSION, MAGIC};
use super::{DisplaySlot, Scoreboard, MAX_SCORE_NAME_LEN};
use crate::{BossBarRegistry, TeamRegistry};
use std::fmt;

/// 单份快照允许的最大计分目标数量。
pub const MAX_OBJECTIVES: usize = 256;
/// 单个计分目标允许的最大得分条目数量。
pub const MAX_ENTRIES_PER_OBJECTIVE: usize = 4096;
/// 单份快照允许的最大队伍数量。
pub const MAX_TEAMS: usize = 256;
/// 单个队伍允许的最大成员数量。
pub const MAX_MEMBERS_PER_TEAM: usize = 4096;
/// 单份快照允许的最大 Boss 血条数量。
pub const MAX_BOSSBARS: usize = 128;
/// 单条 Boss 血条允许的最大可见目标数量。
pub const MAX_TARGETS_PER_BOSSBAR: usize = 4096;
/// 展示文本（显示名、前后缀、血条标题）的最大字节长度。
pub const MAX_DISPLAY_TEXT_LEN: usize = super::codec_wire::MAX_TEXT_LEN;

/// 二进制编解码或校验失败错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreCodecError(pub String);

impl fmt::Display for ScoreCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ScoreCodecError {}

/// 计分板、队伍与 Boss 血条的完整只读/可序列化状态快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandHudSnapshot {
    /// 计分板状态。
    pub scoreboard: Scoreboard,
    /// 队伍注册表。
    pub teams: TeamRegistry,
    /// Boss 血条注册表。
    pub bossbars: BossBarRegistry,
}

/// 将计分板、队伍与 Boss 血条状态编码为确定性 `MWSC` v1 字节流。
pub fn encode_scoreboard_state(
    scoreboard: &Scoreboard,
    teams: &TeamRegistry,
    bossbars: &BossBarRegistry,
) -> Result<Vec<u8>, ScoreCodecError> {
    let mut w = Writer::new();
    w.push_raw(MAGIC);
    w.push_u16(FORMAT_VERSION);

    encode_scoreboard(&mut w, scoreboard)?;
    encode_teams(&mut w, teams)?;
    encode_bossbars(&mut w, bossbars)?;

    Ok(w.finish_with_crc())
}

/// 从 `MWSC` v1 字节流解码并校验计分板、队伍与 Boss 血条状态。
pub fn decode_scoreboard_state(
    bytes: &[u8],
) -> Result<(Scoreboard, TeamRegistry, BossBarRegistry), ScoreCodecError> {
    if bytes.len() < 4 + 2 + 4 {
        return Err(ScoreCodecError("payload too short".to_owned()));
    }
    let body_len = bytes.len() - 4;
    let body = &bytes[..body_len];
    let expected_crc = u32::from_le_bytes([
        bytes[body_len],
        bytes[body_len + 1],
        bytes[body_len + 2],
        bytes[body_len + 3],
    ]);
    let actual_crc = crc32(body);
    if actual_crc != expected_crc {
        return Err(ScoreCodecError(format!(
            "crc32 mismatch: expected {expected_crc:#010x}, got {actual_crc:#010x}"
        )));
    }

    let mut r = Reader::new(body);
    let magic = r.read_magic()?;
    if &magic != MAGIC {
        return Err(ScoreCodecError("invalid magic header".to_owned()));
    }
    let version = r.read_u16("version")?;
    if version != FORMAT_VERSION {
        return Err(ScoreCodecError(format!(
            "unsupported format version: {version}"
        )));
    }

    let scoreboard = decode_scoreboard(&mut r)?;
    let teams = decode_teams(&mut r)?;
    let bossbars = decode_bossbars(&mut r)?;

    if !r.is_empty() {
        return Err(ScoreCodecError("trailing bytes after payload".to_owned()));
    }

    Ok((scoreboard, teams, bossbars))
}

/// 编码 [`CommandHudSnapshot`] 为确定性 `MWSC` v1 字节流。
pub fn encode_hud_snapshot(snapshot: &CommandHudSnapshot) -> Result<Vec<u8>, ScoreCodecError> {
    encode_scoreboard_state(&snapshot.scoreboard, &snapshot.teams, &snapshot.bossbars)
}

/// 从 `MWSC` v1 字节流解码 [`CommandHudSnapshot`]。
pub fn decode_hud_snapshot(bytes: &[u8]) -> Result<CommandHudSnapshot, ScoreCodecError> {
    let (scoreboard, teams, bossbars) = decode_scoreboard_state(bytes)?;
    Ok(CommandHudSnapshot {
        scoreboard,
        teams,
        bossbars,
    })
}

fn encode_scoreboard(w: &mut Writer, scoreboard: &Scoreboard) -> Result<(), ScoreCodecError> {
    let names: Vec<&str> = scoreboard.objective_names().collect();
    w.push_count(names.len(), MAX_OBJECTIVES, "objectives")?;
    for name in names {
        let obj = scoreboard
            .objective(name)
            .ok_or_else(|| ScoreCodecError(format!("missing objective: {name}")))?;
        w.push_str(&obj.name, MAX_SCORE_NAME_LEN, "objective name")?;
        write_criterion(w, &obj.criterion, MAX_SCORE_NAME_LEN)?;
        if obj.display_name.is_empty() {
            return Err(ScoreCodecError(format!(
                "empty display name for objective: {}",
                obj.name
            )));
        }
        w.push_str(&obj.display_name, MAX_DISPLAY_TEXT_LEN, "display name")?;

        let scores = obj.scores_map();
        w.push_count(scores.len(), MAX_ENTRIES_PER_OBJECTIVE, "scores")?;
        for (holder, &value) in scores {
            w.push_str(holder, MAX_SCORE_NAME_LEN, "score holder")?;
            w.push_i64(value);
        }

        let triggers = obj.trigger_enabled_set();
        if !triggers.is_empty() && !obj.criterion.is_trigger() {
            return Err(ScoreCodecError(format!(
                "trigger grants on non-trigger objective: {}",
                obj.name
            )));
        }
        w.push_count(triggers.len(), MAX_ENTRIES_PER_OBJECTIVE, "trigger grants")?;
        for holder in triggers {
            w.push_str(holder, MAX_SCORE_NAME_LEN, "trigger holder")?;
        }
    }

    for slot in DisplaySlot::ALL {
        w.push_opt_str(scoreboard.display(slot), MAX_SCORE_NAME_LEN, slot.word())?;
    }
    Ok(())
}

fn decode_scoreboard(r: &mut Reader<'_>) -> Result<Scoreboard, ScoreCodecError> {
    let mut scoreboard = Scoreboard::new();
    let count = r.read_count(MAX_OBJECTIVES, "objectives")?;
    let mut prev_name = None;

    for _ in 0..count {
        let name = r.read_str(MAX_SCORE_NAME_LEN, "objective name")?;
        check_strict_order(&mut prev_name, &name, "objective")?;
        let criterion = read_criterion(r, MAX_SCORE_NAME_LEN)?;
        let display_name = r.read_str(MAX_DISPLAY_TEXT_LEN, "display name")?;
        if display_name.is_empty() {
            return Err(ScoreCodecError(format!(
                "empty display name for objective: {name}"
            )));
        }
        scoreboard
            .add_objective(&name, criterion, &display_name)
            .map_err(|e| ScoreCodecError(e.to_string()))?;

        let score_count = r.read_count(MAX_ENTRIES_PER_OBJECTIVE, "scores")?;
        let mut prev_holder = None;
        for _ in 0..score_count {
            let holder = r.read_str(MAX_SCORE_NAME_LEN, "score holder")?;
            check_strict_order(&mut prev_holder, &holder, "score holder")?;
            let value = r.read_i64("score value")?;
            scoreboard
                .set_score(&name, &holder, value)
                .map_err(|e| ScoreCodecError(e.to_string()))?;
        }

        let trigger_count = r.read_count(MAX_ENTRIES_PER_OBJECTIVE, "trigger grants")?;
        let mut prev_trigger = None;
        for _ in 0..trigger_count {
            let holder = r.read_str(MAX_SCORE_NAME_LEN, "trigger holder")?;
            check_strict_order(&mut prev_trigger, &holder, "trigger holder")?;
            scoreboard
                .enable_trigger(&name, &holder)
                .map_err(|e| ScoreCodecError(e.to_string()))?;
        }
    }

    for slot in DisplaySlot::ALL {
        let target = r.read_opt_str(MAX_SCORE_NAME_LEN, slot.word())?;
        scoreboard
            .set_display(slot, target.as_deref())
            .map_err(|e| ScoreCodecError(e.to_string()))?;
    }
    Ok(scoreboard)
}
