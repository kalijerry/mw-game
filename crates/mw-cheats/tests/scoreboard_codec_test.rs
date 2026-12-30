use mw_cheats::scoreboard::codec::{
    decode_hud_snapshot, decode_scoreboard_state, encode_hud_snapshot, encode_scoreboard_state,
    CommandHudSnapshot,
};
use mw_cheats::{
    BossBarColor, BossBarRegistry, BossBarStyle, CollisionRule, DisplaySlot, ObjectiveCriterion,
    Scoreboard, TeamColor, TeamRegistry,
};

fn build_sample_snapshot() -> CommandHudSnapshot {
    let mut sb = Scoreboard::new();
    sb.add_objective("points", ObjectiveCriterion::Dummy, "Points")
        .unwrap();
    sb.add_objective("ready", ObjectiveCriterion::Trigger, "Ready")
        .unwrap();
    sb.add_objective(
        "wins",
        ObjectiveCriterion::Custom("stat.win".to_owned()),
        "Wins",
    )
    .unwrap();
    sb.set_score("points", "lin", i64::MIN).unwrap();
    sb.set_score("points", "an", i64::MAX).unwrap();
    sb.set_score("ready", "bo", 3).unwrap();
    sb.enable_trigger("ready", "bo").unwrap();
    sb.set_display(DisplaySlot::Sidebar, Some("points"))
        .unwrap();
    sb.set_display(DisplaySlot::List, Some("wins")).unwrap();
    sb.set_display(DisplaySlot::BelowName, Some("ready"))
        .unwrap();

    let mut teams = TeamRegistry::new();
    let alpha = teams.create("alpha").unwrap();
    alpha.display_name = "Alpha".to_owned();
    alpha.prefix = "[A] ".to_owned();
    alpha.suffix = " *".to_owned();
    alpha.color = TeamColor::Gold;
    alpha.friendly_fire = false;
    alpha.see_friendly_invisibles = true;
    alpha.collision_rule = CollisionRule::PushOtherTeams;
    teams.join("alpha", "an").unwrap();
    teams.join("alpha", "lin").unwrap();

    let beta = teams.create("beta").unwrap();
    beta.color = TeamColor::Cyan;
    beta.collision_rule = CollisionRule::Never;
    teams.join("beta", "bo").unwrap();

    let mut bossbars = BossBarRegistry::new();
    let bar = bossbars.create("raid:stage_1", "Wave 1", 200).unwrap();
    bar.set_value(75);
    bar.color = BossBarColor::Purple;
    bar.style = BossBarStyle::Notched10;
    bar.visible = true;
    bar.add_target("an").unwrap();
    bar.add_target("bo").unwrap();

    CommandHudSnapshot {
        scoreboard: sb,
        teams,
        bossbars,
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320_u32 & mask);
        }
    }
    !crc
}

fn resign(mut body: Vec<u8>) -> Vec<u8> {
    let sum = crc32(&body);
    body.extend_from_slice(&sum.to_le_bytes());
    body
}

#[test]
fn round_trip_full_and_empty_snapshots() {
    let empty = CommandHudSnapshot::default();
    let empty_bytes = encode_hud_snapshot(&empty).unwrap();
    assert_eq!(decode_hud_snapshot(&empty_bytes).unwrap(), empty);

    let sample = build_sample_snapshot();
    let encoded = encode_hud_snapshot(&sample).unwrap();
    let decoded = decode_hud_snapshot(&encoded).unwrap();
    assert_eq!(decoded, sample);

    // 重复编码与按不同顺序插入得到完全一致的字节流。
    let encoded_again =
        encode_scoreboard_state(&sample.scoreboard, &sample.teams, &sample.bossbars).unwrap();
    assert_eq!(encoded, encoded_again);

    let mut sb_rev = Scoreboard::new();
    sb_rev
        .add_objective(
            "wins",
            ObjectiveCriterion::Custom("stat.win".to_owned()),
            "Wins",
        )
        .unwrap();
    sb_rev
        .add_objective("ready", ObjectiveCriterion::Trigger, "Ready")
        .unwrap();
    sb_rev
        .add_objective("points", ObjectiveCriterion::Dummy, "Points")
        .unwrap();
    sb_rev.set_score("points", "an", i64::MAX).unwrap();
    sb_rev.set_score("points", "lin", i64::MIN).unwrap();
    sb_rev.set_score("ready", "bo", 3).unwrap();
    sb_rev.enable_trigger("ready", "bo").unwrap();
    sb_rev
        .set_display(DisplaySlot::BelowName, Some("ready"))
        .unwrap();
    sb_rev.set_display(DisplaySlot::List, Some("wins")).unwrap();
    sb_rev
        .set_display(DisplaySlot::Sidebar, Some("points"))
        .unwrap();

    let (dec_sb, _, _) = decode_scoreboard_state(&encoded).unwrap();
    assert_eq!(dec_sb, sb_rev);
}

#[test]
fn rejects_corrupted_truncated_and_trailing_frames() {
    let bytes = encode_hud_snapshot(&build_sample_snapshot()).unwrap();

    // 截断与尾部多余字节。
    assert!(decode_hud_snapshot(&bytes[..bytes.len() - 1]).is_err());
    let mut with_tail = bytes.clone();
    with_tail.push(0);
    assert!(decode_hud_snapshot(&with_tail).is_err());

    // 翻转载荷比特触发 CRC32 校验失败。
    let mut flipped = bytes.clone();
    flipped[10] ^= 0x01;
    assert!(decode_hud_snapshot(&flipped).is_err());

    // 错误魔数与不支持的版本（重新签名后验证头部校验）。
    let mut bad_magic = bytes[..bytes.len() - 4].to_vec();
    bad_magic[0] = b'X';
    assert!(decode_hud_snapshot(&resign(bad_magic)).is_err());

    let mut bad_ver = bytes[..bytes.len() - 4].to_vec();
    bad_ver[4] = 99;
    assert!(decode_hud_snapshot(&resign(bad_ver)).is_err());
}

#[test]
fn rejects_dangling_display_slot_and_cross_team_duplicates() {
    // 构造一个 sidebar 指向不存在目标的帧。
    let mut body = Vec::new();
    body.extend_from_slice(b"MWSC");
    body.extend_from_slice(&1u16.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes()); // objectives = 0
    body.push(1); // sidebar = Some("missing")
    body.extend_from_slice(&7u32.to_le_bytes());
    body.extend_from_slice(b"missing");
    body.push(0); // list = None
    body.push(0); // below_name = None
    body.extend_from_slice(&0u32.to_le_bytes()); // teams = 0
    body.extend_from_slice(&0u32.to_le_bytes()); // bossbars = 0
    assert!(decode_hud_snapshot(&resign(body)).is_err());

    // 构造跨队重复成员的帧。
    let mut body = Vec::new();
    body.extend_from_slice(b"MWSC");
    body.extend_from_slice(&1u16.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes()); // objectives = 0
    body.extend_from_slice(&[0, 0, 0]); // all slots = None
    body.extend_from_slice(&2u32.to_le_bytes()); // teams = 2
    for name in ["alpha", "beta"] {
        body.extend_from_slice(&(name.len() as u32).to_le_bytes());
        body.extend_from_slice(name.as_bytes());
        body.extend_from_slice(&0u32.to_le_bytes()); // display_name
        body.extend_from_slice(&0u32.to_le_bytes()); // prefix
        body.extend_from_slice(&0u32.to_le_bytes()); // suffix
        body.push(15); // White
        body.push(1); // friendly_fire
        body.push(1); // see_friendly_invisibles
        body.push(0); // Always
        body.extend_from_slice(&1u32.to_le_bytes()); // members = 1
        body.extend_from_slice(&2u32.to_le_bytes());
        body.extend_from_slice(b"an");
    }
    body.extend_from_slice(&0u32.to_le_bytes()); // bossbars = 0
    assert!(decode_hud_snapshot(&resign(body)).is_err());
}

#[test]
fn rejects_bossbar_value_above_max() {
    let mut body = Vec::new();
    body.extend_from_slice(b"MWSC");
    body.extend_from_slice(&1u16.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes()); // objectives = 0
    body.extend_from_slice(&[0, 0, 0]); // all slots = None
    body.extend_from_slice(&0u32.to_le_bytes()); // teams = 0
    body.extend_from_slice(&1u32.to_le_bytes()); // bossbars = 1
    body.extend_from_slice(&4u32.to_le_bytes());
    body.extend_from_slice(b"boss");
    body.extend_from_slice(&0u32.to_le_bytes()); // title
    body.extend_from_slice(&120u64.to_le_bytes()); // value > max
    body.extend_from_slice(&100u64.to_le_bytes()); // max
    body.push(0); // Pink
    body.push(0); // Progress
    body.push(1); // visible
    body.extend_from_slice(&0u32.to_le_bytes()); // targets = 0
    assert!(decode_hud_snapshot(&resign(body)).is_err());
}
