//! 纯底座无头权威端核心细节回归测试。

use anyhow::{Context, Result};
use mw_actions::enchant::{preview_anvil_tx, AnvilRequest, AnvilTxError, RENAME_BASE_XP};
use mw_coord::Coord;
use mw_items::{Grid, ItemStack};
use mw_mod_player::xp_level::{
    level_from_xp, level_progress_ratio, xp_for_level, xp_to_next_level,
};
use mw_mod_vitals::{StatusEffects, StatusKind};
use mw_mod_voxel_sim::{PhysicsRead, PhysicsState, FLUID_STEP_MS};
use mw_network::authority::{
    accounts_api::{FileAccounts, Kind, Policy, Request, FIRST_PLAYER},
    create_world_with, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, LiveClient,
    NewWorldSpec, PlayerMove,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_sandbox::mapping::item_for_block;
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, BlockRegistry, FluidClass, FluidInfo, FluidSpec, Registry};
use std::collections::BTreeMap;

const TICKET: [u8; 32] = [61; 32];
const FAR: Coord = 1_000_000_000_000;

struct MemWorld {
    reg: Registry,
    cells: BTreeMap<[Coord; 3], BlockId>,
}

impl PhysicsRead for MemWorld {
    fn block(&self, pos: [Coord; 3]) -> Option<BlockId> {
        self.cells.get(&pos).copied()
    }
    fn registry(&self) -> &dyn BlockRegistry {
        &self.reg
    }
}

fn mk_fluid(reg: &mut Registry, is_water: bool) -> Result<u8> {
    let (name, texture, class, max_flow, tick_interval) = if is_water {
        ("base:water", 10, FluidClass::Water, 7, 5)
    } else {
        ("base:lava", 22, FluidClass::Lava, 3, 30)
    };
    reg.register_fluid(FluidSpec {
        name: name.into(),
        texture,
        class,
        max_flow,
        tick_interval,
        infinite: is_water,
        translucent: is_water,
        emission: if is_water { 0 } else { 15 },
        light_filter: u8::from(is_water),
    })
    .map_err(anyhow::Error::msg)
}

fn build_lava_world(off: Coord) -> Result<(MemWorld, BlockId, BlockId, BlockId, BlockId, BlockId)> {
    let mut reg = Registry::new();
    let e = anyhow::Error::msg;
    let water = mk_fluid(&mut reg, true)?;
    let glass = reg
        .register(BlockDef::solid("base:volcanic_glass", 20))
        .map_err(e)?;
    let basalt = reg
        .register(BlockDef::solid("base:cooled_basalt", 21))
        .map_err(e)?;
    let lava = mk_fluid(&mut reg, false)?;
    reg.set_fluid_contact(lava, water, glass, basalt)
        .map_err(e)?;
    let w_src = reg.fluid_block(water, FluidInfo::SOURCE).context("w")?;
    let l_src = reg.fluid_block(lava, FluidInfo::SOURCE).context("ls")?;
    let l_flow = reg.fluid_block(lava, 2).context("lf")?;
    let cells = (0..8 as Coord)
        .map(|x| ([off + x, -1, off], glass))
        .collect();
    Ok((MemWorld { reg, cells }, w_src, l_src, l_flow, glass, basalt))
}

#[test]
fn base_tool_sets_and_shield_craft_without_packs() -> Result<()> {
    let (items, recipes) = mw_sandbox::builtin()?;
    for mat in ["wooden", "stone", "copper", "iron"] {
        for tool in ["sword", "hoe"] {
            let key = format!("{mat}_{tool}");
            let id = items.id(&key).with_context(|| format!("missing {key}"))?;
            assert!(!recipes.makers(id).is_empty(), "{key}");
        }
    }
    let shield = items.id("shield_wood").context("missing shield_wood")?;
    assert!(!recipes.makers(shield).is_empty());
    let mut grid = Grid::new(3, 3);
    for slot in [0, 1, 2, 3, 4, 5, 7] {
        let key = if slot == 1 { "stick" } else { "plank" };
        let stack = ItemStack::new(items.id(key).context(key)?, 1);
        grid.cells.set(slot, Some(stack));
    }
    assert_eq!(
        grid.craft_once(&items, &recipes),
        Some(ItemStack::new(shield, 1))
    );
    Ok(())
}

async fn cmd(client: &LiveClient, op: u64, line: &str) -> Result<String> {
    let (_, r) = client
        .submit_server_command(Mode::Tcp, OpId(op), line)
        .await
        .with_context(|| format!("cmd failed: {line}"))?;
    Ok(r.message)
}

#[tokio::test]
async fn base_server_locate_difficulty_and_relative_summon() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let mut spec = NewWorldSpec::new(42);
    spec.packs = Some(Vec::new());
    let [sx, sy, sz] = create_world_with(&dir, &spec)?;
    let floor = mw_world::BlockPos::new(sx, sy, sz);
    let spawn_chunks = [-1, 0, 2].map(|dy| floor.offset([0, dy, 0]).chunk()).into();
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let accounts = FileAccounts::open(home.path().join("acc"), Policy::default())?;
    let mut grants = AuthorityGrants::new();
    grants.open_to(std::sync::Arc::new(accounts), spawn_chunks, [])?;
    grants.grant_commands(
        PlayerId(FIRST_PLAYER),
        [CommandPerm::Player, CommandPerm::Creative],
    );
    let mut cfg = AuthorityConfig::from_saved(&dir, grants);
    cfg.packs = Vec::new();
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let (addr, pin) = (server.local_addr(), id.fingerprint());
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    let req = Request {
        kind: Kind::Register,
        name: "player1",
        password: "secret-1",
        invite: "",
    };
    let sess = LiveClient::new(addr, Trust::Pinned(pin.clone()), TICKET)
        .authenticate(Mode::Tcp, &req)
        .await
        .context("auth")??;
    let client = LiveClient::new(addr, Trust::Pinned(pin), sess.token);
    let (_, spawn) = client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await?;
    let join = PlayerMove {
        lease: spawn.lease,
        sequence: 1,
        pose: Some(spawn.pose),
    };
    client.update_presence(Mode::Tcp, join).await?;
    let locate = cmd(&client, 1, "/locate sanctum").await?;
    assert!(locate.contains("终境圣所方位") && locate.contains("y="));
    assert_eq!(
        cmd(&client, 2, "/difficulty").await?,
        "difficulty is normal"
    );
    assert_eq!(
        cmd(&client, 3, "/difficulty hard").await?,
        "difficulty set to hard"
    );
    assert_eq!(cmd(&client, 4, "/difficulty").await?, "difficulty is hard");
    assert!(cmd(&client, 5, "/difficulty extreme").await.is_err());
    let s1 = cmd(&client, 6, "/summon base:wanderer ~ ~1 ~-2 ephemeral").await?;
    let s2 = cmd(&client, 7, "/summon base:wanderer").await?;
    assert!(s1.starts_with("summoned ") && s2.starts_with("summoned ") && s1 != s2);
    assert!(cmd(&client, 8, "/summon base:wanderer ~NaN 0 0")
        .await
        .is_err());
    handle.abort();
    Ok(())
}

#[test]
fn fluid_water_lava_contact_is_deterministic_at_64bit_coords() -> Result<()> {
    let run = || -> Result<Vec<([Coord; 3], BlockId)>> {
        let (mut w, w_src, l_src, l_flow, glass, basalt) = build_lava_world(FAR)?;
        let cases = [
            ([FAR + 1, 0, FAR], [FAR + 2, 0, FAR], l_src, glass),
            ([FAR + 5, 0, FAR], [FAR + 6, 0, FAR], l_flow, basalt),
            ([FAR + 1, 0, FAR + 4], [FAR + 1, 1, FAR + 4], l_src, glass),
        ];
        let mut st = PhysicsState::new();
        for (lp, wp, lid, _) in cases {
            w.cells.extend([(lp, lid), (wp, w_src)]);
            st.notify_changed(&w, lp);
            st.notify_changed(&w, wp);
        }
        let mut changed = BTreeMap::new();
        for step in 1..=32u64 {
            let sets = st.advance(&w, FLUID_STEP_MS * step).sets;
            w.cells.extend(sets.iter().copied());
            changed.extend(sets);
        }
        for (lp, _, _, want) in cases {
            assert_eq!(changed.get(&lp).copied(), Some(want));
        }
        Ok(changed.into_iter().collect())
    };
    assert_eq!(run()?, run()?);
    Ok(())
}

#[test]
fn signal_block_item_mapping_strips_state_suffixes() -> Result<()> {
    let (items, _) = mw_sandbox::builtin()?;
    let mut reg = Registry::new();
    mw_circuit::register_blocks(&mut reg).map_err(anyhow::Error::msg)?;
    assert!(!reg.is_empty());
    for (b, w) in [
        ("base:indicator_lamp_yellow", "indicator_lamp"),
        ("base:daylight_sensor_inverted", "daylight_sensor"),
        ("base:clock_block_10_on", "clock_block"),
        ("base:signal_gate_xor:west", "signal_gate"),
    ] {
        if items.id(w).is_some() {
            assert_eq!(item_for_block(&items, b).as_deref(), Some(w));
        }
    }
    Ok(())
}

#[test]
fn xp_level_curve_and_anvil_tx_preview_rules() {
    assert_eq!(
        [0, 15, 16, 30, 31].map(xp_to_next_level),
        [7, 37, 42, 112, 121]
    );
    assert_eq!((xp_for_level(16), xp_for_level(31)), (352, 1507));
    assert_eq!((level_from_xp(1506), level_from_xp(1507)), (30, 31));
    assert_eq!(
        (
            level_from_xp(u64::MAX),
            level_progress_ratio(u64::MAX) as u64
        ),
        (u32::MAX, 1)
    );
    let rn = |n: &str| AnvilRequest::Rename {
        current_durability: 100,
        prior_work: 0,
        new_name: n.into(),
    };
    let ok = preview_anvil_tx(&rn("  北境铁刃  "), RENAME_BASE_XP).expect("rename");
    assert_eq!((ok.new_name.as_deref(), ok.restored), (Some("北境铁刃"), 0));
    let mat = AnvilRequest::MaterialRepair {
        max_durability: 100,
        current_durability: 40,
        material_count: 1,
        prior_work: 0,
        new_name: None,
    };
    let p = preview_anvil_tx(&mat, 10).expect("repair");
    assert!(p.restored > 0 && p.new_durability <= 100);
    assert_eq!(
        preview_anvil_tx(&mat, 0).unwrap_err().code(),
        "insufficient_xp"
    );
    assert!(matches!(
        preview_anvil_tx(&rn("   "), 10).unwrap_err(),
        AnvilTxError::Rule(_)
    ));
}

#[test]
fn status_effects_pure_base_semantics() {
    let mut fx = StatusEffects::new();
    fx.apply(StatusKind::FireResist, 0, 5_000);
    fx.apply(StatusKind::SlowFalling, 0, 3_000);
    fx.apply(StatusKind::WaterBreathing, 0, 4_000);
    assert!(
        fx.fire_damage_multiplier() == 0.0
            && fx.fall_damage_negated()
            && fx.has(StatusKind::WaterBreathing)
    );
    fx.tick(3_000);
    assert!(!fx.fall_damage_negated() && fx.has(StatusKind::WaterBreathing));
    fx.tick(1_000);
    assert!(!fx.has(StatusKind::WaterBreathing) && fx.fire_damage_multiplier() == 0.0);
    fx.tick(1_000);
    assert_eq!(fx.fire_damage_multiplier(), 1.0);
    let (mut whole, mut stepped) = (StatusEffects::new(), StatusEffects::new());
    for s in [&mut whole, &mut stepped] {
        s.apply(StatusKind::Regeneration, 0, 5_000);
        s.apply(StatusKind::Poison, 0, 5_000);
    }
    let tw = whole.tick(5_000);
    let (heal, dmg) = (0..10).fold((0, 0), |(h, d), _| {
        let t = stepped.tick(500);
        (h + t.heal, d + t.poison_damage)
    });
    assert_eq!((heal, dmg), (tw.heal, tw.poison_damage));
    assert_eq!((heal, dmg), (2, 4));
}
