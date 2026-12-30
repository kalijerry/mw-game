//! 计分板/队伍/Boss 血条枚举的稳定字节标签映射。

use super::codec::ScoreCodecError;
use super::codec_wire::{Reader, Writer};
use crate::{BossBarColor, BossBarStyle, CollisionRule, ObjectiveCriterion, TeamColor};

pub(super) fn write_criterion(
    w: &mut Writer,
    criterion: &ObjectiveCriterion,
    max_ident: usize,
) -> Result<(), ScoreCodecError> {
    match criterion {
        ObjectiveCriterion::Dummy => {
            w.push_u8(0);
            Ok(())
        }
        ObjectiveCriterion::Trigger => {
            w.push_u8(1);
            Ok(())
        }
        ObjectiveCriterion::Custom(name) => {
            w.push_u8(2);
            w.push_str(name, max_ident, "criterion")
        }
    }
}

pub(super) fn read_criterion(
    r: &mut Reader<'_>,
    max_ident: usize,
) -> Result<ObjectiveCriterion, ScoreCodecError> {
    match r.read_u8("criterion tag")? {
        0 => Ok(ObjectiveCriterion::Dummy),
        1 => Ok(ObjectiveCriterion::Trigger),
        2 => {
            let name = r.read_str(max_ident, "criterion")?;
            ObjectiveCriterion::parse(&name).map_err(|e| ScoreCodecError(e.to_string()))
        }
        other => Err(ScoreCodecError(format!("unknown criterion tag: {other}"))),
    }
}

pub(super) const fn team_color_code(color: TeamColor) -> u8 {
    match color {
        TeamColor::Black => 0,
        TeamColor::DarkBlue => 1,
        TeamColor::DarkGreen => 2,
        TeamColor::DarkCyan => 3,
        TeamColor::DarkRed => 4,
        TeamColor::DarkPurple => 5,
        TeamColor::Gold => 6,
        TeamColor::Gray => 7,
        TeamColor::DarkGray => 8,
        TeamColor::Blue => 9,
        TeamColor::Green => 10,
        TeamColor::Cyan => 11,
        TeamColor::Red => 12,
        TeamColor::LightPurple => 13,
        TeamColor::Yellow => 14,
        TeamColor::White => 15,
    }
}

pub(super) fn team_color_from_code(code: u8) -> Result<TeamColor, ScoreCodecError> {
    match code {
        0 => Ok(TeamColor::Black),
        1 => Ok(TeamColor::DarkBlue),
        2 => Ok(TeamColor::DarkGreen),
        3 => Ok(TeamColor::DarkCyan),
        4 => Ok(TeamColor::DarkRed),
        5 => Ok(TeamColor::DarkPurple),
        6 => Ok(TeamColor::Gold),
        7 => Ok(TeamColor::Gray),
        8 => Ok(TeamColor::DarkGray),
        9 => Ok(TeamColor::Blue),
        10 => Ok(TeamColor::Green),
        11 => Ok(TeamColor::Cyan),
        12 => Ok(TeamColor::Red),
        13 => Ok(TeamColor::LightPurple),
        14 => Ok(TeamColor::Yellow),
        15 => Ok(TeamColor::White),
        other => Err(ScoreCodecError(format!("unknown team color tag: {other}"))),
    }
}

pub(super) const fn collision_rule_code(rule: CollisionRule) -> u8 {
    match rule {
        CollisionRule::Always => 0,
        CollisionRule::Never => 1,
        CollisionRule::PushOtherTeams => 2,
        CollisionRule::PushOwnTeam => 3,
    }
}

pub(super) fn collision_rule_from_code(code: u8) -> Result<CollisionRule, ScoreCodecError> {
    match code {
        0 => Ok(CollisionRule::Always),
        1 => Ok(CollisionRule::Never),
        2 => Ok(CollisionRule::PushOtherTeams),
        3 => Ok(CollisionRule::PushOwnTeam),
        other => Err(ScoreCodecError(format!(
            "unknown collision rule tag: {other}"
        ))),
    }
}

pub(super) const fn bossbar_color_code(color: BossBarColor) -> u8 {
    match color {
        BossBarColor::Pink => 0,
        BossBarColor::Blue => 1,
        BossBarColor::Red => 2,
        BossBarColor::Green => 3,
        BossBarColor::Yellow => 4,
        BossBarColor::Purple => 5,
        BossBarColor::White => 6,
    }
}

pub(super) fn bossbar_color_from_code(code: u8) -> Result<BossBarColor, ScoreCodecError> {
    match code {
        0 => Ok(BossBarColor::Pink),
        1 => Ok(BossBarColor::Blue),
        2 => Ok(BossBarColor::Red),
        3 => Ok(BossBarColor::Green),
        4 => Ok(BossBarColor::Yellow),
        5 => Ok(BossBarColor::Purple),
        6 => Ok(BossBarColor::White),
        other => Err(ScoreCodecError(format!(
            "unknown bossbar color tag: {other}"
        ))),
    }
}

pub(super) const fn bossbar_style_code(style: BossBarStyle) -> u8 {
    match style {
        BossBarStyle::Progress => 0,
        BossBarStyle::Notched6 => 1,
        BossBarStyle::Notched10 => 2,
        BossBarStyle::Notched12 => 3,
        BossBarStyle::Notched20 => 4,
    }
}

pub(super) fn bossbar_style_from_code(code: u8) -> Result<BossBarStyle, ScoreCodecError> {
    match code {
        0 => Ok(BossBarStyle::Progress),
        1 => Ok(BossBarStyle::Notched6),
        2 => Ok(BossBarStyle::Notched10),
        3 => Ok(BossBarStyle::Notched12),
        4 => Ok(BossBarStyle::Notched20),
        other => Err(ScoreCodecError(format!(
            "unknown bossbar style tag: {other}"
        ))),
    }
}
