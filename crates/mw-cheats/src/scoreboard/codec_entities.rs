//! 队伍与 Boss 血条的确定性二进制编解码与不变量校验。

use super::codec::{
    ScoreCodecError, MAX_BOSSBARS, MAX_DISPLAY_TEXT_LEN, MAX_MEMBERS_PER_TEAM,
    MAX_TARGETS_PER_BOSSBAR, MAX_TEAMS,
};
use super::codec_tags::{
    bossbar_color_code, bossbar_color_from_code, bossbar_style_code, bossbar_style_from_code,
    collision_rule_code, collision_rule_from_code, team_color_code, team_color_from_code,
};
use super::codec_wire::{check_strict_order, Reader, Writer};
use crate::{BossBarRegistry, TeamRegistry, MAX_BOSSBAR_ID_LEN, MAX_TEAM_NAME_LEN};
use std::collections::BTreeSet;

pub(super) fn encode_teams(w: &mut Writer, teams: &TeamRegistry) -> Result<(), ScoreCodecError> {
    let names: Vec<&str> = teams.team_names().collect();
    w.push_count(names.len(), MAX_TEAMS, "teams")?;
    for name in names {
        let info = teams
            .get(name)
            .ok_or_else(|| ScoreCodecError(format!("missing team: {name}")))?;
        w.push_str(&info.name, MAX_TEAM_NAME_LEN, "team name")?;
        w.push_str(&info.display_name, MAX_DISPLAY_TEXT_LEN, "team display")?;
        w.push_str(&info.prefix, MAX_DISPLAY_TEXT_LEN, "team prefix")?;
        w.push_str(&info.suffix, MAX_DISPLAY_TEXT_LEN, "team suffix")?;
        w.push_u8(team_color_code(info.color));
        w.push_bool(info.friendly_fire);
        w.push_bool(info.see_friendly_invisibles);
        w.push_u8(collision_rule_code(info.collision_rule));

        let members = info.members();
        w.push_count(members.len(), MAX_MEMBERS_PER_TEAM, "team members")?;
        for member in members {
            w.push_str(member, MAX_TEAM_NAME_LEN, "team member")?;
        }
    }
    Ok(())
}

pub(super) fn decode_teams(r: &mut Reader<'_>) -> Result<TeamRegistry, ScoreCodecError> {
    let mut teams = TeamRegistry::new();
    let count = r.read_count(MAX_TEAMS, "teams")?;
    let mut prev_team = None;
    let mut assigned = BTreeSet::new();

    for _ in 0..count {
        let name = r.read_str(MAX_TEAM_NAME_LEN, "team name")?;
        check_strict_order(&mut prev_team, &name, "team")?;
        let display_name = r.read_str(MAX_DISPLAY_TEXT_LEN, "team display")?;
        let prefix = r.read_str(MAX_DISPLAY_TEXT_LEN, "team prefix")?;
        let suffix = r.read_str(MAX_DISPLAY_TEXT_LEN, "team suffix")?;
        let color = team_color_from_code(r.read_u8("team color")?)?;
        let friendly_fire = r.read_bool("friendly_fire")?;
        let see_friendly_invisibles = r.read_bool("see_friendly_invisibles")?;
        let collision_rule = collision_rule_from_code(r.read_u8("collision_rule")?)?;

        let team = teams
            .create(&name)
            .map_err(|e| ScoreCodecError(e.to_string()))?;
        team.display_name = display_name;
        team.prefix = prefix;
        team.suffix = suffix;
        team.color = color;
        team.friendly_fire = friendly_fire;
        team.see_friendly_invisibles = see_friendly_invisibles;
        team.collision_rule = collision_rule;

        let member_count = r.read_count(MAX_MEMBERS_PER_TEAM, "team members")?;
        let mut prev_member = None;
        for _ in 0..member_count {
            let member = r.read_str(MAX_TEAM_NAME_LEN, "team member")?;
            check_strict_order(&mut prev_member, &member, "team member")?;
            if !assigned.insert(member.clone()) {
                return Err(ScoreCodecError(format!(
                    "member assigned to multiple teams: {member}"
                )));
            }
            teams
                .join(&name, &member)
                .map_err(|e| ScoreCodecError(e.to_string()))?;
        }
    }
    Ok(teams)
}

pub(super) fn encode_bossbars(
    w: &mut Writer,
    bossbars: &BossBarRegistry,
) -> Result<(), ScoreCodecError> {
    let bars = bossbars.bars();
    w.push_count(bars.len(), MAX_BOSSBARS, "bossbars")?;
    for bar in bars.values() {
        w.push_str(&bar.id, MAX_BOSSBAR_ID_LEN, "bossbar id")?;
        w.push_str(&bar.title, MAX_DISPLAY_TEXT_LEN, "bossbar title")?;
        w.push_u64(bar.value());
        w.push_u64(bar.max());
        w.push_u8(bossbar_color_code(bar.color));
        w.push_u8(bossbar_style_code(bar.style));
        w.push_bool(bar.visible);

        let targets = bar.targets();
        w.push_count(targets.len(), MAX_TARGETS_PER_BOSSBAR, "bossbar targets")?;
        for target in targets {
            w.push_str(target, MAX_BOSSBAR_ID_LEN, "bossbar target")?;
        }
    }
    Ok(())
}

pub(super) fn decode_bossbars(r: &mut Reader<'_>) -> Result<BossBarRegistry, ScoreCodecError> {
    let mut bossbars = BossBarRegistry::new();
    let count = r.read_count(MAX_BOSSBARS, "bossbars")?;
    let mut prev_id = None;

    for _ in 0..count {
        let id = r.read_str(MAX_BOSSBAR_ID_LEN, "bossbar id")?;
        check_strict_order(&mut prev_id, &id, "bossbar")?;
        let title = r.read_str(MAX_DISPLAY_TEXT_LEN, "bossbar title")?;
        let value = r.read_u64("bossbar value")?;
        let max = r.read_u64("bossbar max")?;
        if value > max {
            return Err(ScoreCodecError(format!(
                "bossbar {id} value {value} exceeds max {max}"
            )));
        }
        let color = bossbar_color_from_code(r.read_u8("bossbar color")?)?;
        let style = bossbar_style_from_code(r.read_u8("bossbar style")?)?;
        let visible = r.read_bool("bossbar visible")?;

        let bar = bossbars
            .create(&id, &title, max)
            .map_err(|e| ScoreCodecError(e.to_string()))?;
        bar.set_value(value);
        bar.color = color;
        bar.style = style;
        bar.visible = visible;

        let target_count = r.read_count(MAX_TARGETS_PER_BOSSBAR, "bossbar targets")?;
        let mut prev_target = None;
        for _ in 0..target_count {
            let target = r.read_str(MAX_BOSSBAR_ID_LEN, "bossbar target")?;
            check_strict_order(&mut prev_target, &target, "bossbar target")?;
            bar.add_target(&target)
                .map_err(|e| ScoreCodecError(e.to_string()))?;
        }
    }
    Ok(bossbars)
}
