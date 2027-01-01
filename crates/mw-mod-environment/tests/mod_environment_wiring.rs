//! 环境域端到端接线测试：模块装配、命令幂等、存档恢复、差量边界、多维隔离与雷暴确定性。

use mw_mod_environment::{
    commit, EnvironmentDomain, EnvironmentModule, EnvironmentRead, EnvironmentSnapshot,
    EnvironmentStage, EnvironmentState, Intent, Op, ENVIRONMENT_ID, MANIFEST,
};
use mw_runtime::action::Stage as _;
use mw_runtime::{
    BuildError, CommandError, Domain, MemoryStore, ModuleSet, RawCmd, Reject, Scope, WorldConfig,
};
use mw_world::environment::{Environment, TimeOfDay, WeatherRegistry, WEATHER_CLEAR, WEATHER_RAIN};
use mw_world::{
    BlockDef, BlockPos, Chunk, ChunkPos, Registry, World as BlockWorld, LIGHTNING_ROD_BLOCK,
};

const DAY: u64 = 1_200_000;
const SEED: u64 = 0x5eed_1234;

fn build_world(day_length_ms: u64, seed: u64) -> Result<mw_runtime::World, BuildError> {
    let mut modules = ModuleSet::new();
    modules.add(EnvironmentModule::new(
        day_length_ms,
        WeatherRegistry::new(),
        seed,
    ));
    modules.build(WorldConfig {
        tick_ms: 50,
        threads: 1,
        ..WorldConfig::default()
    })
}

fn fresh_state(day_length_ms: u64, seed: u64) -> EnvironmentState {
    let mut env = Environment::new(day_length_ms).unwrap();
    env.set_time_of_day(TimeOfDay::Day.phase_ms(day_length_ms));
    EnvironmentState::new(env, WeatherRegistry::new(), seed)
}

fn stage_for(state: &EnvironmentState, op: Op) -> Result<EnvironmentStage, Reject> {
    let checked = EnvironmentDomain::check(
        state,
        &Intent {
            op,
            expect_rev: Some(state.rev()),
        },
    )?;
    assert_eq!(checked.reads, checked.writes);
    assert_eq!(checked.reads[0].scope, Scope::whole(ENVIRONMENT_ID));
    assert!(checked.ledger.0.is_empty());
    let mut stage = EnvironmentStage::default();
    EnvironmentDomain::apply(state, &mut stage, &checked.plan)?;
    Ok(stage)
}

fn run_domain(state: &mut EnvironmentState, op: Op) -> Result<(), Reject> {
    let stage = stage_for(state, op)?;
    let wire = EnvironmentStage::decode(&stage.encode()).unwrap();
    commit(state, &wire);
    Ok(())
}

fn raw_cmd(op: u64, expected_revision: u64, payload: Vec<u8>) -> RawCmd {
    RawCmd {
        player: 7,
        op,
        expected_revision,
        target: ENVIRONMENT_ID.into(),
        payload,
    }
}

#[test]
fn module_registration_and_invalid_day_length() {
    assert_eq!(MANIFEST.id, "environment");
    assert_eq!(MANIFEST.domains, &[ENVIRONMENT_ID]);
    assert_eq!(MANIFEST.namespaces, &["environment"]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());

    let mut world = build_world(DAY, SEED).unwrap();
    let (sys_rev, snap) = world
        .snapshot_of::<EnvironmentSnapshot>(ENVIRONMENT_ID)
        .unwrap();
    assert_eq!((sys_rev, snap.rev, snap.frozen), (0, 0, false));
    assert_eq!(snap.view.day_length_ms, DAY);
    assert_eq!(snap.view.sim_ms, 0);
    assert_eq!(snap.view.weather, WEATHER_CLEAR);

    world.step().unwrap();
    let (sys_rev_after, snap_after) = world
        .snapshot_of::<EnvironmentSnapshot>(ENVIRONMENT_ID)
        .unwrap();
    assert_eq!(
        (sys_rev_after, snap_after.rev, snap_after.view.sim_ms),
        (0, 0, 0)
    );
    assert!(matches!(build_world(0, SEED), Err(BuildError::Invalid(_))));
}

#[test]
fn world_submit_idempotency_conflict_and_stale_revision() {
    let mut world = build_world(DAY, SEED).unwrap();
    let freeze = EnvironmentStage {
        frozen: Some(true),
        ..Default::default()
    }
    .encode();
    let cmd = raw_cmd(1, 0, freeze.clone());
    let r1 = world.submit(cmd.clone()).unwrap();
    assert_eq!(
        (r1.revision, r1.output.as_slice()),
        (1, &1u64.to_le_bytes()[..])
    );
    assert_eq!(world.submit(cmd).unwrap(), r1);

    let unfreeze = EnvironmentStage {
        frozen: Some(false),
        ..Default::default()
    }
    .encode();
    assert_eq!(
        world.submit(raw_cmd(1, 0, unfreeze)),
        Err(CommandError::Conflict)
    );
    assert_eq!(
        world.submit(raw_cmd(2, 0, freeze)),
        Err(CommandError::Stale {
            expected: 0,
            actual: 1
        })
    );
    assert!(matches!(
        world.submit(raw_cmd(3, 1, vec![0x80])),
        Err(CommandError::Rejected(_))
    ));
    let (_, snap) = world
        .snapshot_of::<EnvironmentSnapshot>(ENVIRONMENT_ID)
        .unwrap();
    assert_eq!((snap.rev, snap.frozen), (1, true));
}

#[test]
fn world_save_load_restores_env_and_resets_ephemeral_flags() {
    let mut world = build_world(DAY, SEED).unwrap();
    let mut model =
        EnvironmentState::new(Environment::new(DAY).unwrap(), WeatherRegistry::new(), SEED);
    let ops = [
        Op::Advance { until_ms: 95_000 },
        Op::SetTime {
            phase_ms: TimeOfDay::Sunset.phase_ms(DAY),
        },
        Op::SetWeather(WEATHER_RAIN.into()),
        Op::FreezeDaylight(true),
    ];
    for (idx, op) in ops.into_iter().enumerate() {
        let stage = stage_for(&model, op.clone()).unwrap();
        run_domain(&mut model, op).unwrap();
        world
            .submit(raw_cmd((idx + 1) as u64, idx as u64, stage.encode()))
            .unwrap();
    }
    let before = world
        .snapshot_of::<EnvironmentSnapshot>(ENVIRONMENT_ID)
        .unwrap()
        .1
        .clone();
    assert!(before.frozen && before.view.weather == WEATHER_RAIN);

    let mut store = MemoryStore::default();
    world.save(&mut store).unwrap();

    let mut restored = build_world(DAY, SEED).unwrap();
    restored.load(&mut store).unwrap();
    assert_eq!(restored.digest(), world.digest());
    let after = restored
        .snapshot_of::<EnvironmentSnapshot>(ENVIRONMENT_ID)
        .unwrap()
        .1;
    assert_eq!(after.view, before.view);
    // 冻结标志不在 v1 载荷里，读档后回到未冻结。
    assert!(!after.frozen);
}

#[test]
fn stage_codec_boundaries_and_empty_noop() {
    let mut state = fresh_state(DAY, SEED);
    let empty = EnvironmentStage::default();
    assert!(empty.is_empty() && empty.encode() == vec![0]);
    assert_eq!(EnvironmentStage::decode(&[0]).unwrap(), empty);
    commit(&mut state, &empty);
    assert_eq!(state.rev(), 0);

    let ok = EnvironmentStage {
        weather: Some("w".repeat(128)),
        ..Default::default()
    };
    assert_eq!(EnvironmentStage::decode(&ok.encode()).unwrap(), ok);
    let too_long = EnvironmentStage {
        weather: Some("w".repeat(129)),
        ..Default::default()
    };
    let empty_id = EnvironmentStage {
        weather: Some(String::new()),
        ..Default::default()
    };
    assert!(EnvironmentStage::decode(&too_long.encode()).is_err());
    assert!(EnvironmentStage::decode(&empty_id.encode()).is_err());
    assert!(EnvironmentStage::decode(&[8, 2]).is_err());
    assert!(EnvironmentStage::decode(&[8, 1, 0]).is_err());
    assert!(EnvironmentStage::decode(&[0x20]).is_err());
}

#[test]
fn multi_dimension_isolation_and_phase_boundaries() {
    let mut dim_a = fresh_state(DAY, 101);
    let mut dim_b = fresh_state(DAY / 2, 202);
    run_domain(&mut dim_a, Op::SetTime { phase_ms: DAY - 1 }).unwrap();
    assert!(matches!(
        run_domain(&mut dim_a, Op::SetTime { phase_ms: DAY }),
        Err(Reject::Invalid(_))
    ));
    assert_eq!(dim_a.env().phase_ms(), DAY - 1);
    assert_eq!(dim_b.rev(), 0);
    assert_eq!(dim_b.env().phase_ms(), TimeOfDay::Day.phase_ms(DAY / 2));

    let mut split_b = dim_b.clone();
    let target_ms = 25 * 60_000 + 321;
    run_domain(
        &mut dim_b,
        Op::Advance {
            until_ms: target_ms,
        },
    )
    .unwrap();
    for step in [50_000u64, 150_000, 600_000, target_ms] {
        run_domain(&mut split_b, Op::Advance { until_ms: step }).unwrap();
    }
    assert_eq!(split_b.env().to_bytes(), dim_b.env().to_bytes());
    assert_eq!((dim_a.seed(), dim_b.seed()), (101, 202));
}

#[test]
fn hazard_thunder_guards_and_determinism() {
    let mut state = fresh_state(DAY, SEED);
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let rod = reg
        .register(BlockDef::solid(LIGHTNING_ROD_BLOCK, 2))
        .unwrap();
    let c0 = ChunkPos::new(0, 0, 0);
    let mut world = BlockWorld::new();
    world.insert_chunk(c0, Chunk::default());
    for x in 0..16i64 {
        for z in 0..16i64 {
            world.set_block(BlockPos::new(x, 0, z), stone);
        }
    }
    let rod_pos = BlockPos::new(4, 1, 7);
    world.set_block(rod_pos, rod);

    assert!(state
        .thunder_strikes_between(&world, &reg, 0, 1_000, &[c0], 1)
        .is_empty());
    run_domain(&mut state, Op::SetWeather("base:thunder".into())).unwrap();
    assert!(state
        .thunder_strikes_between(&world, &reg, 0, 1_000, &[], 1)
        .is_empty());

    let first = state.thunder_strikes_between(&world, &reg, 0, 2_000, &[c0], 1);
    let second = state.thunder_strikes_between(&world, &reg, 0, 2_000, &[c0], 1);
    assert_eq!(first, second);
    assert!(!first.is_empty());
    assert_eq!(first[0].rod, Some(rod_pos));
    assert!(first.iter().all(|s| s.ignite.is_none()));

    assert!(state.do_fire_tick());
    state.set_do_fire_tick(false);
    assert!(!state.do_fire_tick());
    let no_fire = state.thunder_strikes_between(&world, &reg, 0, 2_000, &[c0], 1);
    assert_eq!(no_fire, first);
}
