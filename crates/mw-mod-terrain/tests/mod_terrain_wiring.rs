//! Integration wiring tests for the public `mw-mod-terrain` contract.

use mw_mod_terrain::{
    break_spec_from, chunk_of, commit, decode_v1, encode_v1, home, partner_clears, BlockPos,
    BreakSpec, ContainerKind, Intent, TerrainDomain, TerrainRead, TerrainStage, TerrainState,
    TerrainV1, TerrainWrite, BED_NO_ROOM, MANIFEST, NO_ROOM, STATE_VERSION, TERRAIN_ID,
};
use mw_runtime::action::Stage;
use mw_runtime::{Domain, Reject, Scope, ScopeKey, SemVer};
use mw_sandbox::{bed, doors};
use mw_world::{
    coord, BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, Coord, LocalPos, Registry, AIR,
    CHUNK_SIZE, UNBREAKABLE,
};
use std::collections::BTreeMap;

struct WiringHost {
    reg: Registry,
    chunks: BTreeMap<ChunkPos, Chunk>,
    state: TerrainState,
    set_calls: usize,
    set_many_calls: Vec<([Coord; 3], usize)>,
    water: BlockId,
    kelp: BlockId,
    slab: BlockId,
    double_slab: BlockId,
}

impl WiringHost {
    fn new(loaded: &[[Coord; 3]]) -> Self {
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("base:stone", 10)).unwrap();
        mw_sandbox::blocks::register_basic_blocks(&mut reg).unwrap();
        doors::register_door_blocks(&mut reg).unwrap();
        bed::register_bed_block(&mut reg).unwrap();
        let mut rock = BlockDef::solid("base:bedrock", 0);
        rock.break_ms = UNBREAKABLE;
        reg.register(rock).unwrap();
        if reg.lookup("base:chest").is_none() {
            reg.register(BlockDef::solid("base:chest", 20)).unwrap();
        }
        if reg.lookup("base:furnace").is_none() {
            reg.register(BlockDef::solid("base:furnace", 30)).unwrap();
        }
        let non_solid = |name| BlockDef {
            solid: false,
            ..BlockDef::solid(name, 1)
        };
        let water = reg.register(non_solid("base:water")).unwrap();
        let kelp = reg.register(non_solid("base:kelp")).unwrap();
        let slab = reg.register(BlockDef::solid("base:slab_half", 5)).unwrap();
        let double_slab = reg.register(BlockDef::solid("base:slab_full", 10)).unwrap();
        let chunks = loaded
            .iter()
            .map(|c| (ChunkPos::new(c[0], c[1], c[2]), Chunk::default()))
            .collect();
        Self {
            reg,
            chunks,
            state: TerrainState::default(),
            set_calls: 0,
            set_many_calls: Vec::new(),
            water,
            kelp,
            slab,
            double_slab,
        }
    }

    fn id(&self, name: &str) -> BlockId {
        self.reg.lookup(name).unwrap()
    }

    fn split(pos: BlockPos) -> (ChunkPos, LocalPos) {
        let c = chunk_of(pos);
        let l = pos.map(|v| v.rem_euclid(coord(CHUNK_SIZE)) as u8);
        (
            ChunkPos::new(c[0], c[1], c[2]),
            LocalPos::new(l[0], l[1], l[2]),
        )
    }

    fn run(&mut self, intent: Intent, now_ms: u64) -> Result<Vec<[Coord; 3]>, Reject> {
        let checked = TerrainDomain::check(&*self, &intent)?;
        assert!(checked.ledger.0.is_empty());
        let mut stage = TerrainStage::default();
        TerrainDomain::apply(&*self, &mut stage, &checked.plan)?;
        let decoded = TerrainStage::decode(&stage.encode()).expect("stage decode");
        let mut state = std::mem::take(&mut self.state);
        let touched = commit(self, &mut state, &decoded, now_ms);
        self.state = state;
        Ok(touched)
    }
}

impl TerrainRead for WiringHost {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        let (c, l) = Self::split(pos);
        self.chunks.get(&c).map(|ch| ch.get(l))
    }
    fn chunk_rev(&self, chunk: [Coord; 3]) -> Option<u64> {
        self.chunks
            .contains_key(&ChunkPos::new(chunk[0], chunk[1], chunk[2]))
            .then(|| self.state.rev(chunk))
    }
    fn break_spec(&self, block: BlockId) -> Option<BreakSpec> {
        break_spec_from(&self.reg, block, |name| Some(name.to_owned()))
    }
    fn solid(&self, pos: BlockPos) -> bool {
        self.block(pos).is_some_and(|b| self.reg.is_solid(b))
    }
    fn liquid(&self, pos: BlockPos) -> bool {
        self.block(pos) == Some(self.water)
    }
    fn submerged_in(&self, block: BlockId) -> Option<BlockId> {
        (block == self.kelp).then_some(self.water)
    }
    fn block_id(&self, name: &str) -> Option<BlockId> {
        self.reg.lookup(name)
    }
    fn body(&self, block: BlockId) -> Option<mw_world::Body> {
        self.reg.body(block).cloned()
    }
    fn stacked(&self, pos: BlockPos, _face: u8, block: BlockId) -> Option<BlockId> {
        (self.block(pos) == Some(self.slab) && block == self.slab).then_some(self.double_slab)
    }
}

impl TerrainWrite for WiringHost {
    fn set(&mut self, pos: BlockPos, block: BlockId) {
        self.set_calls += 1;
        let (c, l) = Self::split(pos);
        self.chunks.get_mut(&c).unwrap().set(l, block);
    }
    fn set_many(&mut self, chunk: [Coord; 3], sets: &[(BlockPos, BlockId)]) {
        self.set_many_calls.push((chunk, sets.len()));
        for &(pos, block) in sets {
            let (c, l) = Self::split(pos);
            self.chunks.get_mut(&c).unwrap().set(l, block);
        }
    }
}

#[test]
fn manifest_and_constants_match_domain_identity() {
    assert_eq!(TERRAIN_ID, "base:terrain");
    assert_eq!(TerrainDomain::ID, TERRAIN_ID);
    assert_eq!(STATE_VERSION, 1);
    assert_eq!(MANIFEST.id, "terrain");
    assert_eq!(MANIFEST.version, SemVer::new(0, 2, 0));
    assert_eq!(MANIFEST.engine_min, SemVer::new(0, 2, 0));
    assert!(MANIFEST.deps.is_empty());
    assert!(MANIFEST.conflicts.is_empty());
    assert_eq!(MANIFEST.namespaces, &["terrain"]);
    assert_eq!(MANIFEST.domains, &[TERRAIN_ID]);
    assert!(!NO_ROOM.is_empty() && !BED_NO_ROOM.is_empty());
}

#[test]
fn lifecycle_stack_door_water_and_break_specs() {
    let mut h = WiringHost::new(&[[0, 0, 0], [0, 1, 0]]);
    let (stone, lc) = (h.id("base:stone"), h.id(doors::WOODEN_DOOR_LOWER_CLOSED));
    let (lo, uo) = (
        h.id(doors::WOODEN_DOOR_LOWER_OPEN),
        h.id(doors::WOODEN_DOOR_UPPER_OPEN),
    );
    assert_eq!(
        h.break_spec(h.id("base:chest")).unwrap().container,
        Some(ContainerKind::Chest)
    );
    assert_eq!(
        h.break_spec(h.id("base:furnace")).unwrap().container,
        Some(ContainerKind::Furnace)
    );
    assert!(!h.break_spec(h.id("base:bedrock")).unwrap().breakable());

    let slab = h.slab;
    let slab_pos = [2, 3, 4];
    let place = |pos, block, expect| Intent::Place { pos, block, expect };
    let stack = |expect| Intent::Stack {
        pos: slab_pos,
        face: 1,
        block: slab,
        expect,
    };
    h.run(place(slab_pos, slab, Some(0)), 10).unwrap();
    let scope = Scope {
        domain: TERRAIN_ID,
        key: ScopeKey::Chunk([0, 0, 0]),
    };
    assert_eq!(
        TerrainDomain::check(&h, &stack(Some(0))).unwrap_err(),
        Reject::Stale {
            scope,
            expected: 0,
            actual: 1,
        }
    );
    h.run(stack(Some(1)), 20).unwrap();
    assert_eq!(h.block(slab_pos), Some(h.double_slab));

    let water_pos = [3, 0, 0];
    assert_eq!(
        h.run(place(water_pos, h.kelp, None), 25).unwrap_err(),
        Reject::Invalid("只能放在水里")
    );
    h.set(water_pos, h.water);
    h.run(place(water_pos, h.kelp, None), 30).unwrap();
    let rm_water = Intent::Remove {
        pos: water_pos,
        expect: None,
    };
    h.run(rm_water, 40).unwrap();
    assert_eq!(h.block(water_pos), Some(h.water));

    let door_pos = [0, 15, 0];
    let touched = h.run(place(door_pos, lc, None), 50).unwrap();
    assert_eq!(touched, vec![[0, 0, 0], [0, 1, 0]]);
    let toggle = Intent::DoorToggle {
        lower: door_pos,
        expect: None,
    };
    h.run(toggle, 60).unwrap();
    assert_eq!(
        (h.block(door_pos), h.block([0, 16, 0])),
        (Some(lo), Some(uo))
    );
    assert_eq!(
        partner_clears(&h, door_pos, lo).unwrap(),
        vec![([0, 16, 0], AIR)]
    );
    assert_eq!(home(&h, [0, 15, 0]), [0, 15, 0]);
    h.run(place([1, 0, 0], stone, None), 70).unwrap();
    assert_eq!((h.state.rev([0, 0, 0]), h.state.rev([0, 1, 0])), (7, 2));
}

#[test]
fn bulk_commit_and_64bit_coord_roundtrip_are_deterministic() {
    let far_a: [Coord; 3] = [1_000_000_000, -2, 3_000_000_000];
    let far_b: [Coord; 3] = [-4_000_000_000, 0, 5];
    assert_eq!(chunk_of([-1, -1, -1]), [-1, -1, -1]);
    assert_eq!(
        chunk_of([far_a[0] * coord(CHUNK_SIZE), -1, 0]),
        [far_a[0], -1, 0]
    );
    let run = || {
        let mut h = WiringHost::new(&[far_a, far_b]);
        let stone = h.id("base:stone");
        let mut stage = TerrainStage::default();
        for i in 0..140 as Coord {
            let x = far_a[0] * coord(CHUNK_SIZE) + (i % 16);
            let y = far_a[1] * coord(CHUNK_SIZE) + ((i / 16) % 16);
            stage.set([x, y, far_a[2] * coord(CHUNK_SIZE)], stone);
            let bx = far_b[0] * coord(CHUNK_SIZE) + (i % 16);
            let bz = far_b[2] * coord(CHUNK_SIZE) + ((i / 16) % 16);
            stage.set([bx, 0, bz], stone);
        }
        let decoded_stage = TerrainStage::decode(&stage.encode()).unwrap();
        let mut state = std::mem::take(&mut h.state);
        let touched = commit(&mut h, &mut state, &decoded_stage, 123);
        h.state = state;
        assert_eq!(touched, vec![far_b, far_a]);
        assert_eq!(h.set_calls, 0);
        assert_eq!(h.set_many_calls, vec![(far_b, 140), (far_a, 140)]);
        assert_eq!((h.state.rev(far_a), h.state.rev(far_b)), (1, 1));
        assert_eq!(h.state.placements, 280);
        let v1 = TerrainV1 {
            placements: h.state.placements,
            names: vec!["base:air".into(), "base:stone".into()],
            chunks: h.chunks.clone(),
        };
        let bytes = encode_v1(&v1);
        assert_eq!(decode_v1(&bytes).unwrap(), v1);
        (bytes, h.state.take_changes())
    };
    assert_eq!(run(), run());

    let top_chunk = [0, Coord::MAX.div_euclid(coord(CHUNK_SIZE)), 0];
    let h = WiringHost::new(&[top_chunk]);
    let lc = h.id(doors::WOODEN_DOOR_LOWER_CLOSED);
    let err = TerrainDomain::check(
        &h,
        &Intent::Place {
            pos: [0, Coord::MAX, 0],
            block: lc,
            expect: None,
        },
    )
    .unwrap_err();
    assert_eq!(err, Reject::Invalid("坐标越界"));
}
