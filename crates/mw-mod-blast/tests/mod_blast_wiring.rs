//! Integration tests for `mw-mod-blast` public API wiring and core invariants.

use mw_mod_blast::{
    classify, decode_v1, encode_v1, is_plain_building, BlastRead, BlastState, Blown, Cell,
    CellKind, ChunkCells, Exposure, Pos, Rules, Spoils, BLAST_ID, CHARGE_BLOCK, CHARGE_LIT_BLOCK,
    DEFAULT_SPEED, HAND_FUSE_MS, MANIFEST, MAX_FUSE_MS, MAX_SPEED, MAX_STEPS, SIGNAL_FUSE_MS,
    STATE_VERSION, STEP_MS,
};
use mw_runtime::{coord, Coord, SemVer};
use mw_world::block::UNBREAKABLE;
use mw_world::{BlockDef, BlockId, BlockRegistry, HarvestReq, Registry, ToolKind, AIR};
use std::collections::BTreeMap;

const STONE: Cell = Cell::new(22, CellKind::Breakable);

struct GridWorld {
    origin: Pos,
    half: Coord,
    cells: BTreeMap<Pos, Cell>,
}

impl GridWorld {
    fn new(origin: Pos, half: Coord) -> Self {
        let cells = BTreeMap::new();
        Self {
            origin,
            half,
            cells,
        }
    }

    fn apply(&mut self, blown: &Blown) {
        for &p in blown.fired.iter().chain(&blown.broken) {
            if self.cell(p).is_some() {
                self.cells.insert(p, Cell::AIR);
            }
        }
    }

    fn advance_all(&mut self, state: &mut BlastState, dt_ms: u64) -> (Vec<Pos>, Vec<Pos>) {
        let (mut fired, mut broken, mut guard) = (Vec::new(), Vec::new(), 0usize);
        while !state.is_idle() {
            for blown in state.advance(self, state.now_ms() + dt_ms) {
                self.apply(&blown);
                fired.extend(blown.fired);
                broken.extend(blown.broken);
            }
            guard += 1;
            assert!(guard < 2_000, "blast did not settle");
        }
        fired.sort_unstable();
        broken.sort_unstable();
        (fired, broken)
    }
}

impl BlastRead for GridWorld {
    fn cell(&self, p: Pos) -> Option<Cell> {
        let out = |i| !(self.origin[i] - self.half..self.origin[i] + self.half).contains(&p[i]);
        if out(0) || out(1) || out(2) {
            return None;
        }
        let base = if p[1] < self.origin[1] {
            STONE
        } else {
            Cell::AIR
        };
        Some(self.cells.get(&p).copied().unwrap_or(base))
    }

    fn chunk(&self, c: Pos, out: &mut ChunkCells) -> bool {
        let base = c.map(|v| v * 16);
        for (i, slot) in out.iter_mut().enumerate() {
            let l = [i & 15, i >> 8, (i >> 4) & 15].map(|v| coord(v.try_into().unwrap()));
            let Some(cell) = self.cell([base[0] + l[0], base[1] + l[1], base[2] + l[2]]) else {
                return false;
            };
            *slot = cell;
        }
        true
    }
}

fn p(x: Coord, y: Coord, z: Coord) -> Pos {
    [x, y, z]
}

#[test]
fn manifest_and_constants_are_stable() {
    assert_eq!(MANIFEST.id, "blast");
    assert_eq!(MANIFEST.version, SemVer::new(0, 2, 0));
    assert_eq!(MANIFEST.namespaces, &["blast"]);
    assert_eq!(MANIFEST.domains, &[BLAST_ID]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!((BLAST_ID, STATE_VERSION, STEP_MS), ("base:blast", 1, 50));
    const {
        assert!(MAX_STEPS > 0 && SIGNAL_FUSE_MS <= HAND_FUSE_MS && HAND_FUSE_MS <= MAX_FUSE_MS);
        assert!(DEFAULT_SPEED >= 1 && DEFAULT_SPEED <= MAX_SPEED);
    }
}

#[test]
fn rules_classify_and_wreck_wiring() {
    let mut reg = Registry::new();
    let mut add =
        |name: &str, usable: bool, harvest: Option<HarvestReq>, break_ms: u32, liquid: bool| {
            let mut def = BlockDef::solid(name, 1);
            def.break_ms = break_ms;
            def.usable = usable;
            def.harvest = harvest;
            def.liquid = liquid;
            reg.register(def).unwrap()
        };
    let pick = Some(HarvestReq {
        kind: ToolKind::Pickaxe,
        min_tier: 2,
    });
    let dirt = add("base:dirt", false, None, 1, false);
    let stone = add("base:stone", false, pick, 1, false);
    let bedrock = add("base:bedrock", false, None, UNBREAKABLE, false);
    let water = add("base:water", false, None, 1, true);
    let tnt = add(CHARGE_BLOCK, false, None, 1, false);
    let tnt_lit = add(CHARGE_LIT_BLOCK, false, None, 1, false);
    let chest = add("base:chest", true, None, 1, false);
    let door_lo = add("base:oak_door_lower_closed", true, None, 1, false);
    let door_hi = add("base:oak_door_upper_closed", true, None, 1, false);
    let gearbox = add("base:gearbox", false, None, 1, false);
    let deco_wall = add("base:deco_wall", false, None, 1, false);
    let deco_case = add("base:deco_medal_case", false, None, 1, false);
    assert!(is_plain_building("base:deco_wall") && is_plain_building("base:dye_red"));
    assert!(!is_plain_building("base:deco_medal_case") && !is_plain_building("base:dye_vat"));
    assert_eq!(
        classify(&BlockDef::solid(CHARGE_BLOCK, 0), true),
        Cell::CHARGE
    );
    let rules = Rules::new(&reg, |n| {
        n.contains("_door_")
            || matches!(
                n,
                "base:dirt" | "base:stone" | "base:bedrock" | "base:water"
            )
    });
    assert!(!rules.is_empty() && rules.len() == reg.len());
    assert_eq!(rules.cell(BlockId(u32::MAX)), Cell::HARD);
    for id in [tnt, tnt_lit] {
        assert_eq!(rules.cell(id), Cell::CHARGE);
    }
    assert_eq!(rules.cell(water), Cell::new(32, CellKind::Open));
    for id in [bedrock, chest, gearbox, deco_case] {
        assert_eq!(rules.cell(id), Cell::HARD);
    }
    assert_eq!(rules.cell(deco_wall).kind, CellKind::Breakable);
    assert!(rules.cell(stone).resist > rules.cell(dirt).resist);
    let live: BTreeMap<Pos, BlockId> = [
        (p(0, 0, 0), tnt),
        (p(1, 0, 0), door_lo),
        (p(1, 1, 0), door_hi),
        (p(2, 0, 0), door_lo),
        (p(3, 0, 0), dirt),
        (p(4, 0, 0), chest),
        (p(5, 0, 0), AIR),
    ]
    .into();
    let blown = Blown {
        fired: vec![p(0, 0, 0), p(5, 0, 0)],
        broken: vec![p(1, 0, 0), p(1, 1, 0), p(2, 0, 0), p(3, 0, 0), p(4, 0, 0)],
        armed: vec![],
    };
    let (air, spoils) = rules.wreck(&blown, |pos| live.get(&pos).copied(), |id| Some(id.0));
    assert_eq!(air, vec![p(0, 0, 0), p(1, 0, 0), p(1, 1, 0), p(3, 0, 0)]);
    assert!(spoils
        .piles(|_| 64)
        .iter()
        .all(|(s, _, c)| air.contains(s) && *c >= 1));
}

#[test]
fn lifecycle_ignite_advance_and_entity_exposure() {
    let mut world = GridWorld::new([coord(0); 3], coord(32));
    let (charge, wall, bystander) = (p(0, 2, 0), p(1, 2, 0), p(-1, 2, 0));
    world.cells.insert(wall, STONE);
    world.cells.insert(charge, Cell::CHARGE);
    let mut state = BlastState::at(0);
    assert!(state.is_idle() && !state.is_busy());
    assert_eq!(state.ignite(&world, &[wall], STEP_MS), 0);
    assert_eq!(state.ignite(&world, &[charge], 14 * STEP_MS), 1);
    assert_eq!(state.ignite(&world, &[charge], 12 * STEP_MS), 0);
    assert!(state.is_lit(charge) && !state.is_idle());
    assert_eq!(state.soonest().next(), Some((charge, 12 * STEP_MS)));
    assert_eq!(state.lit().next(), Some((charge, 12 * STEP_MS)));
    let (mut saw_armed, mut saw_fired, mut dmg) = (false, false, 0u32);
    let mut exp = Exposure::default();
    for tick in 1..=24 {
        for blown in state.advance(&world, tick * STEP_MS) {
            saw_armed |= blown.armed.contains(&charge);
            saw_fired |= blown.fired.contains(&charge);
            world.apply(&blown);
        }
        if let Some(hit) = state.expose(&mut exp, bystander) {
            dmg += hit.damage;
            assert!(hit.push[0] <= 0);
        }
        state.close_round();
    }
    assert!(saw_armed && saw_fired && dmg > 0 && state.is_idle());
    assert!(state.expose(&mut exp, bystander).is_none());
}

#[test]
fn determinism_across_cadence_and_midwave_codec_roundtrip() {
    let sites = [p(0, 1, 0), p(1, 1, 0), p(0, 1, 1)];
    let make = || {
        let mut w = GridWorld::new([coord(0); 3], coord(32));
        for &at in &sites {
            w.cells.insert(at, Cell::CHARGE);
        }
        let mut s = BlastState::at(0);
        assert_eq!(s.ignite(&w, &sites, STEP_MS), sites.len());
        (w, s)
    };
    let (mut w_fine, mut s_fine) = make();
    let res_fine = w_fine.advance_all(&mut s_fine, STEP_MS);
    let (mut w_coarse, mut s_coarse) = make();
    let res_coarse = w_coarse.advance_all(&mut s_coarse, u64::from(MAX_STEPS) * STEP_MS);
    let (mut w_save, mut s_save) = make();
    let (mut pre_fired, mut pre_broken) = (Vec::new(), Vec::new());
    for b in s_save.advance(&w_save, STEP_MS) {
        w_save.apply(&b);
        pre_fired.extend(b.fired);
        pre_broken.extend(b.broken);
    }
    let bytes = encode_v1(&s_save);
    let mut restored = decode_v1(&bytes).unwrap();
    assert_eq!(encode_v1(&restored), bytes);
    let (mut post_fired, mut post_broken) = w_save.advance_all(&mut restored, STEP_MS);
    post_fired.extend(pre_fired);
    post_broken.extend(pre_broken);
    post_fired.sort_unstable();
    post_broken.sort_unstable();
    assert!(!res_fine.0.is_empty() && !res_fine.1.is_empty());
    assert_eq!(res_fine, res_coarse);
    assert_eq!(res_fine, (post_fired, post_broken));
    assert!(restored.is_idle());
}

#[test]
fn codec_and_state_boundaries_hold() {
    assert!(decode_v1(&[]).is_err());
    let mut state = BlastState::at(100);
    state.set_speed(0);
    assert_eq!(state.speed(), 1);
    state.set_speed(MAX_SPEED + 50);
    assert_eq!(state.speed(), MAX_SPEED);

    let mut world = GridWorld::new([coord(0); 3], coord(32));
    let charge = p(0, 2, 0);
    world.cells.insert(charge, Cell::CHARGE);
    assert_eq!(state.ignite(&world, &[charge], 4 * STEP_MS), 1);
    state.skip_to(50);
    assert_eq!(state.now_ms(), 100);
    state.skip_to(300);
    assert_eq!(
        (state.now_ms(), state.lit().next()),
        (300, Some((charge, 4 * STEP_MS)))
    );

    state.drop_backlog();
    assert!(state.detonate_at(&world, p(2, 2, 0)));
    assert!(!state.detonate_at(&world, p(100, 0, 0)));
    state.drop_wave();
    assert!(state.is_lit(charge));
    let mut bytes = encode_v1(&state);
    assert!(decode_v1(&bytes).is_ok());
    bytes.push(0);
    assert!(decode_v1(&bytes).is_err());
    bytes.pop();
    *bytes.last_mut().unwrap() = 9;
    assert!(decode_v1(&bytes).is_err());
    let mut spoils = Spoils::default();
    for i in 0..512 {
        spoils.add([coord(i % 16), coord(i / 16), coord(0)], 3);
    }
    let piles = spoils.piles(|_| 16);
    assert!(piles.len() <= 2 && piles.iter().all(|&(_, item, n)| item == 3 && n <= 16));
}

#[test]
fn wide_coord_roundtrip_matches_origin() {
    let off = Coord::try_from(1_000_000_i64).unwrap();
    let mut world = GridWorld::new([off, coord(0), off], coord(32));
    let charge = [off, coord(4), off];
    world.cells.insert(charge, Cell::CHARGE);
    let mut state = BlastState::at(0);
    assert_eq!(state.ignite(&world, &[charge], STEP_MS), 1);
    let bytes = encode_v1(&state);
    let mut restored = decode_v1(&bytes).unwrap();
    assert_eq!(encode_v1(&restored), bytes);
    assert_eq!(world.advance_all(&mut restored, STEP_MS).0, vec![charge]);
}
