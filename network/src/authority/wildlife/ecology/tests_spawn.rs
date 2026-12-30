//! 纯底座生态暗洞光照 0 刷怪与和平模式清场测试。

use super::spawn::{build_cell_flags, collect_despawns, light_at, try_spawn_one, SpawnArgs};
use crate::authority::terrain::TerrainSnapshot;
use crate::authority::wildlife::Wildlife;
use mw_runtime::MemoryStore;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, AIR};
use std::collections::BTreeSet;

fn open_wildlife(seed: i64, loaded: BTreeSet<ChunkPos>) -> Wildlife {
    let mut store = MemoryStore::default();
    Wildlife::open(&mut store, seed, 0, &loaded, Default::default()).unwrap()
}

#[test]
fn peaceful_despawns_base_night_mobs_and_dark_cave_spawns_only_at_light_zero() {
    let mut loaded = BTreeSet::new();
    let mut terrain = TerrainSnapshot {
        placements: 0,
        chunks: Default::default(),
        log: Default::default(),
    };
    let stone = BlockId(1);
    let grass = BlockId(2);
    let torch = BlockId(3);
    let block_names = vec![
        "base:air".to_owned(),
        "base:stone".to_owned(),
        "base:grass".to_owned(),
        "base:torch_floor".to_owned(),
    ];
    let flags = build_cell_flags(&block_names);
    for cx in -4..=4 {
        for cz in -4..=4 {
            let cp = ChunkPos::new(cx, 0, cz);
            loaded.insert(cp);
            let mut ch = Chunk::filled(AIR);
            for lx in 0..16 {
                for lz in 0..16 {
                    ch.set(BlockPos::new(lx, 0, lz).local(), grass);
                    // 建一层密封石顶制造 y=1..=2 的全黑洞穴空间。
                    ch.set(BlockPos::new(lx, 4, lz).local(), stone);
                }
            }
            terrain.chunks.insert(cp, ch);
        }
    }
    assert_eq!(light_at(&terrain, &flags, [0, 1, 0], 0), (0, 0));
    terrain
        .chunks
        .get_mut(&ChunkPos::new(0, 0, 0))
        .unwrap()
        .set(BlockPos::new(0, 1, 0).local(), torch);
    assert!(light_at(&terrain, &flags, [1, 1, 0], 0).1 > 0);

    let mut w = open_wildlife(99, loaded);
    let spawned = (0..8)
        .filter_map(|_| {
            try_spawn_one(
                &mut w,
                SpawnArgs {
                    terrain: &terrain,
                    flags: &flags,
                    players_mm: &[[500, 1_000, 500]],
                    sim: None,
                    sky_penalty: 0,
                    is_night: false,
                    peaceful: false,
                    spawn_night: true,
                    spawn_passive: false,
                    now_ms: 5_000,
                    seed: 99,
                },
            )
        })
        .collect::<Vec<_>>();
    assert!(!spawned.is_empty(), "白天全黑洞穴应刷出纯底座夜间敌怪");
    let gone = collect_despawns(&w, &[[500, 1_000, 500]], true, 5_000, 99);
    assert_eq!(
        gone.len(),
        spawned.len(),
        "和平模式应立即清理全部纯底座敌怪"
    );
}

#[test]
fn daytime_lit_grass_spawns_passive_animals_but_not_night_mobs() {
    let mut loaded = BTreeSet::new();
    let mut terrain = TerrainSnapshot {
        placements: 0,
        chunks: Default::default(),
        log: Default::default(),
    };
    let grass = BlockId(1);
    let flags = build_cell_flags(&["base:air".to_owned(), "base:grass".to_owned()]);
    for cx in -4..=4 {
        for cz in -4..=4 {
            let cp = ChunkPos::new(cx, 0, cz);
            loaded.insert(cp);
            let mut ch = Chunk::filled(AIR);
            for lx in 0..16 {
                for lz in 0..16 {
                    ch.set(BlockPos::new(lx, 0, lz).local(), grass);
                }
            }
            terrain.chunks.insert(cp, ch);
        }
    }
    let mut w = open_wildlife(17, loaded);
    let spawned = (0..8)
        .filter_map(|_| {
            try_spawn_one(
                &mut w,
                SpawnArgs {
                    terrain: &terrain,
                    flags: &flags,
                    players_mm: &[[500, 1_000, 500]],
                    sim: None,
                    sky_penalty: 0,
                    is_night: false,
                    peaceful: false,
                    spawn_night: true,
                    spawn_passive: true,
                    now_ms: 5_000,
                    seed: 17,
                },
            )
        })
        .collect::<Vec<_>>();
    assert!(!spawned.is_empty(), "昼间露天草地应刷出纯底座被动动物");
    assert!(
        w.active_actors_all()
            .into_iter()
            .all(|(_, kind, _)| super::rules::is_base_passive_animal(&kind)),
        "昼间露天光照大于 0 时不得刷出敌怪"
    );
}

#[test]
fn pending_hits_queue_is_capped_and_drains_across_extra_dims() {
    use super::MAX_PENDING_HITS;
    use crate::authority::combat::MobHit;
    use mw_session::PlayerId;

    let mut eco = super::EcologyHost::default();
    for i in 0..(MAX_PENDING_HITS + 5) {
        eco.push_hit(MobHit {
            at_ms: i as u64,
            mob: i as u64,
            player: PlayerId(1),
            damage: 1,
            attacker_pos_mm: [0, 0, 0],
            knockback_mm_s: [0, 0, 0],
        });
    }
    let drained = eco.take_hits();
    assert_eq!(drained.len(), MAX_PENDING_HITS);
    assert_eq!(drained.first().unwrap().mob, 5, "超限应丢弃最旧记录");
    assert_eq!(drained.last().unwrap().mob, (MAX_PENDING_HITS + 4) as u64);

    // 验证主维度与停放额外维度均被 take_base_ecology_hits 一并排空。
    let mut world = mw_runtime::ModuleSet::new()
        .build(mw_runtime::WorldConfig::default())
        .unwrap();
    world.advance(50).unwrap();
    let names = std::sync::Arc::new(mw_world::NameTable::from_names(vec!["base:air".into()]));
    let mut st = crate::authority::state::AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    let dim_id = mw_worldgen::dimension::DimensionId::parse("base:cinder_rift").unwrap();
    let extra_world = mw_runtime::ModuleSet::new()
        .build(mw_runtime::WorldConfig::default())
        .unwrap();
    st.add_extra_dim_for_test(dim_id.clone(), extra_world, Default::default());
    st.dim.wildlife.ecology_mut().push_hit(MobHit {
        at_ms: 10,
        mob: 1,
        player: PlayerId(1),
        damage: 2,
        attacker_pos_mm: [0, 0, 0],
        knockback_mm_s: [0, 0, 0],
    });
    st.in_dim(&dim_id, |s| {
        s.dim.wildlife.ecology_mut().push_hit(MobHit {
            at_ms: 20,
            mob: 2,
            player: PlayerId(1),
            damage: 3,
            attacker_pos_mm: [0, 0, 0],
            knockback_mm_s: [0, 0, 0],
        });
    })
    .unwrap();
    let mut mobs: Vec<u64> = st
        .take_base_ecology_hits()
        .into_iter()
        .map(|h| h.mob)
        .collect();
    mobs.sort();
    assert_eq!(mobs, vec![1, 2]);
    assert!(st.take_base_ecology_hits().is_empty());
}

#[test]
fn attack_rejects_zero_hp_record_without_duplicate_drops() {
    let mut w = open_wildlife(7, BTreeSet::from([ChunkPos::new(0, 0, 0)]));
    let id = w
        .spawn_with(
            "base:night_stalker",
            [1_000, 1_000, 1_000],
            mw_runtime::Residency::Ephemeral,
        )
        .unwrap();
    w.ecology_mut().adopt(id, "base:night_stalker", 0);
    assert_eq!(w.ecology_mut().apply_damage(id, 999), Some(0));
    assert!(w.ecology().records.get(&id).is_none_or(|r| r.hp == 0));
    // 死亡后立即 despawn/kill 会清理记录，不再允许后续击杀。
    w.kill(id);
    assert!(!w.ecology().records.contains_key(&id));
}
