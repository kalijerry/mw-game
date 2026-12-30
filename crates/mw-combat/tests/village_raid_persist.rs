use mw_combat::{
    village_hero_reward, RaidParticipant, RaidPersistError, RaidStepEvent, RaidTriggerArea,
    VillageHeroRecord, VillageRaidSnapshot, VillageRaidState, VILLAGE_RAID_CODEC_VERSION,
    VILLAGE_RAID_MAGIC,
};
use mw_coord::Coord;

fn sample_area(center: [Coord; 3]) -> RaidTriggerArea {
    RaidTriggerArea {
        center,
        radius: 64,
        active_village: true,
    }
}

#[test]
fn roundtrip_active_snapshot_with_extreme_coords_and_canonical_order() {
    let center: [Coord; 3] = [Coord::MIN.saturating_add(128), 64, Coord::MAX];
    let mut state = VillageRaidState::try_start(3, center, sample_area(center))
        .expect("raid start")
        .with_timings(10, 5_000);
    assert!(matches!(
        state.advance_ticks(10, true),
        RaidStepEvent::WaveStarted { wave: 1, .. }
    ));
    assert_eq!(state.record_kills(2, true), RaidStepEvent::None);

    let mut snap_a = VillageRaidSnapshot::new(state);
    snap_a.upsert_participant(200, 1, 1).expect("p200");
    snap_a.upsert_participant(100, 1, 1).expect("p100");
    snap_a.hero_records.push(VillageHeroRecord {
        player_id: 200,
        reward: village_hero_reward(3),
        remaining_ticks: 1_000,
        gift_claimed: false,
    });
    snap_a.hero_records.push(VillageHeroRecord {
        player_id: 100,
        reward: village_hero_reward(1),
        remaining_ticks: 500,
        gift_claimed: true,
    });

    let mut snap_b = VillageRaidSnapshot::new(state);
    snap_b.upsert_participant(100, 1, 1).expect("p100");
    snap_b.upsert_participant(200, 1, 1).expect("p200");
    snap_b.hero_records.push(VillageHeroRecord {
        player_id: 100,
        reward: village_hero_reward(1),
        remaining_ticks: 500,
        gift_claimed: true,
    });
    snap_b.hero_records.push(VillageHeroRecord {
        player_id: 200,
        reward: village_hero_reward(3),
        remaining_ticks: 1_000,
        gift_claimed: false,
    });

    let bytes_a = snap_a.encode_binary().expect("encode a");
    let bytes_b = snap_b.encode_binary().expect("encode b");
    assert_eq!(bytes_a, bytes_b, "encoding must be canonical");
    assert_eq!(&bytes_a[..4], &VILLAGE_RAID_MAGIC);
    assert_eq!(bytes_a[4], VILLAGE_RAID_CODEC_VERSION);

    let decoded = VillageRaidSnapshot::decode_binary(&bytes_a).expect("decode");
    assert_eq!(decoded, snap_b);
}

#[test]
fn rejects_corrupted_header_version_truncation_and_trailing() {
    let center: [Coord; 3] = [0, 64, 0];
    let state = VillageRaidState::try_start(1, center, sample_area(center)).expect("raid start");
    let encoded = VillageRaidSnapshot::new(state)
        .encode_binary()
        .expect("encode");

    let mut bad_magic = encoded.clone();
    bad_magic[0] = b'X';
    assert_eq!(
        VillageRaidSnapshot::decode_binary(&bad_magic),
        Err(RaidPersistError::InvalidMagic)
    );

    let mut bad_ver = encoded.clone();
    bad_ver[4] = VILLAGE_RAID_CODEC_VERSION + 1;
    assert_eq!(
        VillageRaidSnapshot::decode_binary(&bad_ver),
        Err(RaidPersistError::UnsupportedVersion(
            VILLAGE_RAID_CODEC_VERSION + 1
        ))
    );

    assert_eq!(
        VillageRaidSnapshot::decode_binary(&encoded[..encoded.len() - 1]),
        Err(RaidPersistError::Truncated)
    );

    let mut trailing = encoded.clone();
    trailing.push(0);
    assert_eq!(
        VillageRaidSnapshot::decode_binary(&trailing),
        Err(RaidPersistError::TrailingBytes)
    );
}

#[test]
fn rejects_invalid_invariants_on_encode_and_decode() {
    let center: [Coord; 3] = [10, 64, -10];
    let mut state = VillageRaidState::try_start(1, center, sample_area(center))
        .expect("raid start")
        .with_timings(10, 2_000);
    state.advance_ticks(10, true);
    state.record_kills(1, true);

    // 参战者击杀总数大于状态机累计击杀
    let mut over_kills = VillageRaidSnapshot::new(state);
    over_kills.participants.push(RaidParticipant {
        player_id: 7,
        kills: 2,
        participated_waves_mask: 0b001,
    });
    assert_eq!(
        over_kills.encode_binary(),
        Err(RaidPersistError::InvalidKillCount)
    );

    // 重复玩家 ID
    let mut dup_player = VillageRaidSnapshot::new(state);
    dup_player.participants.push(RaidParticipant {
        player_id: 42,
        kills: 0,
        participated_waves_mask: 0b001,
    });
    dup_player.participants.push(RaidParticipant {
        player_id: 42,
        kills: 1,
        participated_waves_mask: 0b001,
    });
    assert_eq!(
        dup_player.encode_binary(),
        Err(RaidPersistError::DuplicatePlayerId(42))
    );

    // 超出总波数的参战位掩码
    let mut bad_mask = VillageRaidSnapshot::new(state);
    bad_mask.participants.push(RaidParticipant {
        player_id: 9,
        kills: 0,
        participated_waves_mask: 0b1000,
    });
    assert_eq!(
        bad_mask.encode_binary(),
        Err(RaidPersistError::InvalidWaveMask(0b1000))
    );

    // 村落英雄剩余刻数超过总持续刻数
    let mut bad_hero = VillageRaidSnapshot::new(state);
    let reward = village_hero_reward(1);
    bad_hero.hero_records.push(VillageHeroRecord {
        player_id: 9,
        reward,
        remaining_ticks: reward.duration_ticks + 1,
        gift_claimed: false,
    });
    assert_eq!(
        bad_hero.encode_binary(),
        Err(RaidPersistError::InvalidHeroRemainingTicks)
    );
}

#[test]
fn tick_hero_records_expires_deterministically() {
    let center: [Coord; 3] = [0, 64, 0];
    let state = VillageRaidState::try_start(2, center, sample_area(center)).expect("raid start");
    let mut snap = VillageRaidSnapshot::new(state);
    let reward = village_hero_reward(2);
    snap.hero_records.push(VillageHeroRecord {
        player_id: 1,
        reward,
        remaining_ticks: 100,
        gift_claimed: false,
    });
    snap.hero_records.push(VillageHeroRecord {
        player_id: 2,
        reward,
        remaining_ticks: 250,
        gift_claimed: true,
    });

    assert_eq!(snap.tick_hero_records(100), 1);
    assert_eq!(snap.hero_records.len(), 1);
    assert_eq!(snap.hero_records[0].player_id, 2);
    assert_eq!(snap.hero_records[0].remaining_ticks, 150);
}
