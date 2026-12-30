use std::collections::BTreeMap;

use mw_coord::Coord;
use mw_village::village_styles::{BuildingKind, VillageStyle, WorkstationKind};
use mw_village::villager_life::{
    choose_activity, day_phase, match_iron_golem_pattern, match_snow_golem_pattern,
    should_spawn_iron_golem, try_breed, DayPhase, GolemSpawnCtx, LifeRecord, VillagerActivity,
    BREED_FOOD_THRESHOLD, CARVED_GOURD_BLOCK, IRON_BLOCK_ID, IRON_GOLEM_COOLDOWN_MS, SNOW_BLOCK_ID,
    SNOW_GOLEM_LEAVES_SNOW_TRAIL, SNOW_GOLEM_PROJECTILE,
};
use mw_village::Profession;

const DAY_MS: u64 = 1_200_000;

#[test]
fn six_village_styles_and_buildings_cover_all_biomes() {
    assert_eq!(VillageStyle::ALL.len(), 6);
    assert_eq!(BuildingKind::ALL.len(), 6);
    assert_eq!(VillageStyle::from_biome("desert"), VillageStyle::Desert);
    assert_eq!(VillageStyle::from_biome("savanna"), VillageStyle::Savanna);
    assert_eq!(VillageStyle::from_biome("taiga"), VillageStyle::Taiga);
    assert_eq!(
        VillageStyle::from_biome("snowfield"),
        VillageStyle::Snowfield
    );
    assert_eq!(
        VillageStyle::from_biome("autumn_grove"),
        VillageStyle::AutumnGrove
    );
    assert_eq!(VillageStyle::from_biome("unknown"), VillageStyle::Meadow);

    for style in VillageStyle::ALL {
        assert!(!style.id().is_empty());
        assert!(!style.label_key().is_empty());
        assert_eq!(style.buildings().len(), BuildingKind::ALL.len());
        let p = style.palette();
        assert!(!p.wall.is_empty() && !p.roof.is_empty() && !p.crop.is_empty());
    }
}

#[test]
fn workstations_biject_to_all_thirteen_professions() {
    assert_eq!(WorkstationKind::ALL.len(), Profession::ALL.len());
    for (ws, prof) in WorkstationKind::ALL.iter().zip(Profession::ALL.iter()) {
        assert_eq!(ws.profession(), *prof);
        assert_eq!(WorkstationKind::for_profession(*prof), *ws);
        assert_eq!(WorkstationKind::from_block_id(ws.block_id()), Some(*ws));
    }
    assert_eq!(
        WorkstationKind::from_block_id("decarver"),
        Some(WorkstationKind::Grindstone)
    );
}

#[test]
fn schedule_and_threat_override_are_deterministic() {
    let at_hour = |h: u64| h * (DAY_MS / 24);
    assert_eq!(day_phase(at_hour(2), DAY_MS), DayPhase::Sleep);
    assert_eq!(day_phase(at_hour(6), DAY_MS), DayPhase::Wake);
    assert_eq!(day_phase(at_hour(9), DAY_MS), DayPhase::Work);
    assert_eq!(day_phase(at_hour(12), DAY_MS), DayPhase::Gather);
    assert_eq!(day_phase(at_hour(15), DAY_MS), DayPhase::Work);
    assert_eq!(day_phase(at_hour(19), DAY_MS), DayPhase::Idle);
    assert_eq!(day_phase(at_hour(22), DAY_MS), DayPhase::Sleep);

    assert_eq!(
        choose_activity(DayPhase::Work, false),
        VillagerActivity::Work
    );
    assert_eq!(
        choose_activity(DayPhase::Gather, false),
        VillagerActivity::Gather
    );
    assert_eq!(
        choose_activity(DayPhase::Sleep, false),
        VillagerActivity::Sleep
    );
    assert_eq!(
        choose_activity(DayPhase::Sleep, true),
        VillagerActivity::Flee
    );
}

#[test]
fn workstation_claim_lock_and_twice_daily_restock() {
    let mut v = LifeRecord::new_adult(1);
    let bed_pos: [Coord; 3] = [10, 64, -20];
    let ws1: [Coord; 3] = [12, 64, -20];
    let ws2: [Coord; 3] = [14, 64, -20];

    v.claim_bed(bed_pos);
    assert_eq!(v.bed, Some(bed_pos));

    assert!(v.claim_workstation(ws1, WorkstationKind::Lectern));
    assert_eq!(v.profession, Some(Profession::Librarian));

    // 未交易时释放工位回到无职业，且可转职。
    v.release_workstation();
    assert_eq!(v.profession, None);
    assert!(v.claim_workstation(ws2, WorkstationKind::BlastFurnace));
    assert_eq!(v.profession, Some(Profession::Armorer));

    // 产生交易经验后锁定职业，不可切换为其他工位。
    v.xp = 10;
    assert!(!v.claim_workstation(ws1, WorkstationKind::Lectern));
    assert!(v.claim_workstation(ws1, WorkstationKind::BlastFurnace));

    // 每日最多补货两次：上午槽位一次、下午槽位一次，隔日重置。
    let morning = 9 * (DAY_MS / 24);
    let afternoon = 15 * (DAY_MS / 24);
    assert!(!v
        .restock
        .try_restock(morning, DAY_MS, false, DayPhase::Work));
    assert!(!v
        .restock
        .try_restock(morning, DAY_MS, true, DayPhase::Gather));
    assert!(v.restock.try_restock(morning, DAY_MS, true, DayPhase::Work));
    assert!(!v
        .restock
        .try_restock(morning + 1_000, DAY_MS, true, DayPhase::Work));
    assert!(v
        .restock
        .try_restock(afternoon, DAY_MS, true, DayPhase::Work));
    assert!(!v
        .restock
        .try_restock(afternoon + 1_000, DAY_MS, true, DayPhase::Work));
    assert!(v
        .restock
        .try_restock(DAY_MS + morning, DAY_MS, true, DayPhase::Work));
}

#[test]
fn breeding_consumes_food_and_requires_spare_bed() {
    let mut a = LifeRecord::new_adult(1);
    let mut b = LifeRecord::new_adult(2);
    a.food_points = BREED_FOOD_THRESHOLD;
    b.food_points = BREED_FOOD_THRESHOLD;

    assert!(try_breed(&mut a, &mut b, 0, 3).is_none());
    let child = try_breed(&mut a, &mut b, 1, 3).expect("should breed child");
    assert!(child.is_child);
    assert_eq!(child.id, 3);
    assert_eq!(a.food_points, 0);
    assert_eq!(b.food_points, 0);

    let mut c = child;
    assert!(!c.claim_workstation([0, 64, 0], WorkstationKind::Composter));
}

#[test]
fn iron_golem_spawn_rules_and_manual_golem_patterns() {
    let base = GolemSpawnCtx {
        villager_count: 3,
        has_claimed_beds: true,
        panicked: true,
        gathering: false,
        golem_nearby: false,
        now_ms: 50_000,
        last_spawn_ms: None,
    };
    assert!(should_spawn_iron_golem(&base));
    assert!(!should_spawn_iron_golem(&GolemSpawnCtx {
        golem_nearby: true,
        ..base
    }));
    assert!(!should_spawn_iron_golem(&GolemSpawnCtx {
        last_spawn_ms: Some(50_000 - IRON_GOLEM_COOLDOWN_MS + 1),
        ..base
    }));
    assert!(!should_spawn_iron_golem(&GolemSpawnCtx {
        panicked: false,
        gathering: true,
        villager_count: 4,
        ..base
    }));
    assert!(should_spawn_iron_golem(&GolemSpawnCtx {
        panicked: false,
        gathering: true,
        villager_count: 5,
        ..base
    }));

    // 铁傀儡 T 字结构（含超大 64 位 Coord 验证）。
    let hx: Coord = 10_000_000_000;
    let hz: Coord = -10_000_000_000;
    let mut blocks: BTreeMap<[Coord; 3], &'static str> = BTreeMap::new();
    blocks.insert([hx, 66, hz], CARVED_GOURD_BLOCK);
    blocks.insert([hx, 65, hz], IRON_BLOCK_ID);
    blocks.insert([hx, 64, hz], IRON_BLOCK_ID);
    blocks.insert([hx, 65, hz - 1], IRON_BLOCK_ID);
    blocks.insert([hx, 65, hz + 1], IRON_BLOCK_ID);
    let iron = match_iron_golem_pattern([hx, 66, hz], |p| blocks.get(&p).copied())
        .expect("should match iron golem");
    assert_eq!(iron.len(), 5);

    // 雪傀儡双雪块结构与特性常量。
    let mut snow_blocks: BTreeMap<[Coord; 3], &'static str> = BTreeMap::new();
    snow_blocks.insert([hx, 66, hz], CARVED_GOURD_BLOCK);
    snow_blocks.insert([hx, 65, hz], SNOW_BLOCK_ID);
    snow_blocks.insert([hx, 64, hz], SNOW_BLOCK_ID);
    let snow = match_snow_golem_pattern([hx, 66, hz], |p| snow_blocks.get(&p).copied())
        .expect("should match snow golem");
    assert_eq!(snow.len(), 3);
    const { assert!(SNOW_GOLEM_LEAVES_SNOW_TRAIL) };
    assert_eq!(SNOW_GOLEM_PROJECTILE, "snowball");

    // 极端坐标下不 panic。
    assert!(
        match_iron_golem_pattern([Coord::MIN, 0, Coord::MAX], |_| Some(IRON_BLOCK_ID)).is_none()
    );
    assert!(
        match_snow_golem_pattern([Coord::MAX, 1, Coord::MIN], |_| Some(CARVED_GOURD_BLOCK))
            .is_none()
    );
}
