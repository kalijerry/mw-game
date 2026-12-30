//! 运行时多维度注册、跨维隔离、拒收语义、步长无关确定性与远坐标 64 位 `Coord` 接线测试。

use mw_runtime::{
    BlockPos, BuildError, Builder, CommandError, Context, Coord, MemoryStore, Module, ModuleSet,
    RawCmd, RegionGrid, RegistryError, Stage, System, Wake, World, WorldConfig,
};
use std::collections::BTreeMap;

const DIM_KIND: &str = "dimension";
const DIM_SURFACE: &str = "base:surface";
const DIM_CINDER: &str = "base:cinder_rift";
const DIM_VAULT: &str = "base:deep_vault";
const SYS_SURFACE: &str = "base:dim_surface";
const SYS_CINDER: &str = "base:dim_cinder_rift";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct DimState {
    dim_id: String,
    ticks: u64,
    accum: u64,
    anchors: BTreeMap<u64, [Coord; 3]>,
}

struct DimSys {
    sys_name: &'static str,
    dim_id: &'static str,
    state: DimState,
}

impl DimSys {
    fn new(sys_name: &'static str, dim_id: &'static str) -> Self {
        let state = DimState {
            dim_id: dim_id.to_owned(),
            ..DimState::default()
        };
        Self {
            sys_name,
            dim_id,
            state,
        }
    }
}

fn read_u64(bytes: &[u8], off: usize) -> Result<u64, String> {
    let slice = bytes.get(off..off + 8).ok_or("short u64")?;
    Ok(u64::from_le_bytes(slice.try_into().map_err(|_| "u64")?))
}

fn read_coord(bytes: &[u8], off: usize) -> Result<Coord, String> {
    let slice = bytes.get(off..off + 8).ok_or("short coord")?;
    Ok(Coord::from_le_bytes(slice.try_into().map_err(|_| "coord")?))
}

fn encode_anchor(id: u64, pos: [Coord; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    out.extend_from_slice(&id.to_le_bytes());
    for c in pos {
        out.extend_from_slice(&c.to_le_bytes());
    }
    out
}

fn decode_anchor(bytes: &[u8]) -> Result<(u64, [Coord; 3]), String> {
    if bytes.len() != 32 {
        return Err("payload must be 32 bytes".into());
    }
    Ok((
        read_u64(bytes, 0)?,
        [
            read_coord(bytes, 8)?,
            read_coord(bytes, 16)?,
            read_coord(bytes, 24)?,
        ],
    ))
}

impl System for DimSys {
    type Snapshot = DimState;
    fn name(&self) -> &'static str {
        self.sys_name
    }
    fn stage(&self) -> Stage {
        Stage::Sim
    }
    fn first_wake(&self) -> Wake {
        Wake::At(100)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        self.state.ticks += 1;
        let mix = ctx.now_ms() ^ ctx.seed() ^ (self.state.anchors.len() as u64);
        self.state.accum = self.state.accum.wrapping_add(mix);
        ctx.changed();
        Wake::At(ctx.now_ms() + 100)
    }
    fn command(&mut self, _player: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let (id, pos) = decode_anchor(payload)?;
        if id == 0 {
            return Err("anchor id must be non-zero".into());
        }
        self.state.anchors.insert(id, pos);
        let delta = (self.dim_id.len() as u64) ^ id ^ pos[0].unsigned_abs().rotate_left(3);
        self.state.accum = self.state.accum.wrapping_add(delta);
        Ok(id.to_le_bytes().to_vec())
    }
    fn snapshot(&self) -> DimState {
        self.state.clone()
    }
    fn save(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&self.state.ticks.to_le_bytes());
        out.extend_from_slice(&self.state.accum.to_le_bytes());
        out.extend_from_slice(&(self.state.anchors.len() as u64).to_le_bytes());
        for (&id, pos) in &self.state.anchors {
            out.extend_from_slice(&encode_anchor(id, *pos));
        }
        out
    }
    fn restore(&self, _version: u32, bytes: &[u8]) -> Result<Self, String> {
        let ticks = read_u64(bytes, 0)?;
        let accum = read_u64(bytes, 8)?;
        let count = read_u64(bytes, 16)? as usize;
        if bytes.len() != 24 + count * 32 {
            return Err("corrupt anchor table".into());
        }
        let mut anchors = BTreeMap::new();
        for i in 0..count {
            let (id, pos) = decode_anchor(&bytes[24 + i * 32..24 + (i + 1) * 32])?;
            anchors.insert(id, pos);
        }
        Ok(Self {
            sys_name: self.sys_name,
            dim_id: self.dim_id,
            state: DimState {
                dim_id: self.dim_id.to_owned(),
                ticks,
                accum,
                anchors,
            },
        })
    }
}

struct MultiDimMod {
    dims: &'static [&'static str],
    declare_kind: bool,
}

impl Module for MultiDimMod {
    fn id(&self) -> &'static str {
        "base:dimensions"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        if self.declare_kind {
            reg.kind(DIM_KIND);
        }
        reg.ids(DIM_KIND, self.dims.iter().map(|&s| s.to_owned()))?;
        b.system(DimSys::new(SYS_SURFACE, DIM_SURFACE))?;
        b.system(DimSys::new(SYS_CINDER, DIM_CINDER))?;
        Ok(())
    }
}

fn build_world(dims: &'static [&'static str], tick_ms: u32, threads: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(MultiDimMod {
        dims,
        declare_kind: true,
    });
    set.build(WorldConfig {
        tick_ms,
        threads,
        seed: 0x5EED_6261,
    })
    .unwrap()
}

fn submit_anchor(w: &mut World, target: &str, player: u64, op: u64, id: u64, pos: [Coord; 3]) {
    let rev = w.revision(target).unwrap();
    w.submit(RawCmd {
        player,
        op,
        expected_revision: rev,
        target: target.into(),
        payload: encode_anchor(id, pos),
    })
    .unwrap();
}

#[test]
fn dimension_registration_is_order_independent_and_isolated() {
    let mut w1 = build_world(&[DIM_SURFACE, DIM_CINDER, DIM_VAULT], 50, 1);
    let w2 = build_world(&[DIM_VAULT, DIM_SURFACE, DIM_CINDER], 50, 1);
    for id in [DIM_SURFACE, DIM_CINDER, DIM_VAULT] {
        assert_eq!(w1.handle(DIM_KIND, id), w2.handle(DIM_KIND, id));
        assert!(w1.handle(DIM_KIND, id).is_some());
    }
    assert_eq!(w1.handle(DIM_KIND, "base:unknown_dim"), None);
    assert_eq!(w1.names(DIM_KIND).unwrap().names().len(), 3);

    let rev_cinder_before = w1.revision(SYS_CINDER).unwrap();
    submit_anchor(&mut w1, SYS_SURFACE, 1, 1, 7, [12, 64, -8]);
    let (rev_surface, snap_surface) = w1.snapshot_of::<DimState>(SYS_SURFACE).unwrap();
    let (rev_cinder, snap_cinder) = w1.snapshot_of::<DimState>(SYS_CINDER).unwrap();
    assert_eq!(rev_surface, 1);
    assert_eq!(snap_surface.anchors.get(&7), Some(&[12, 64, -8]));
    assert_eq!(rev_cinder, rev_cinder_before);
    assert!(snap_cinder.anchors.is_empty());
}

#[test]
fn invalid_duplicate_and_unknown_dimension_requests_are_rejected() {
    let build_err = |dims: &'static [&'static str], declare_kind: bool| {
        let mut set = ModuleSet::new();
        set.add(MultiDimMod { dims, declare_kind });
        set.build(WorldConfig::default())
    };
    assert!(matches!(
        build_err(&[DIM_SURFACE, DIM_SURFACE], true),
        Err(BuildError::Registry(RegistryError::DuplicateId { .. }))
    ));
    assert!(matches!(
        build_err(&["Bad:Name"], true),
        Err(BuildError::Registry(RegistryError::InvalidId(_)))
    ));
    assert!(matches!(
        build_err(&[DIM_SURFACE], false),
        Err(BuildError::Registry(RegistryError::UnclaimedContent(_)))
    ));

    let mut w = build_world(&[DIM_SURFACE, DIM_CINDER], 50, 1);
    let raw = |player, op, target: &str, payload| RawCmd {
        player,
        op,
        expected_revision: 0,
        target: target.into(),
        payload,
    };
    let miss = raw(1, 1, "base:dim_missing", encode_anchor(1, [0, 0, 0]));
    assert!(matches!(
        w.submit(miss),
        Err(CommandError::UnknownTarget(_))
    ));
    let short = raw(1, 2, SYS_SURFACE, vec![1, 2, 3]);
    assert!(matches!(w.submit(short), Err(CommandError::Rejected(_))));
    let zero = raw(1, 3, SYS_SURFACE, encode_anchor(0, [1, 2, 3]));
    assert!(matches!(w.submit(zero), Err(CommandError::Rejected(_))));

    let ok_cmd = raw(2, 10, SYS_CINDER, encode_anchor(9, [4, 5, 6]));
    assert_eq!(w.submit(ok_cmd.clone()).unwrap(), w.submit(ok_cmd).unwrap());
    let conflict = raw(2, 10, SYS_CINDER, encode_anchor(10, [4, 5, 6]));
    assert_eq!(w.submit(conflict), Err(CommandError::Conflict));
}

#[test]
fn step_size_and_thread_count_produce_identical_digest() {
    let run = |step_ms: u64, threads: usize| -> (u64, DimState, DimState) {
        let mut w = build_world(&[DIM_SURFACE, DIM_CINDER, DIM_VAULT], 50, threads);
        submit_anchor(&mut w, SYS_SURFACE, 1, 1, 11, [100, 20, -200]);
        submit_anchor(&mut w, SYS_CINDER, 1, 2, 22, [-100, 40, 200]);
        for _ in 0..(1000 / step_ms) {
            w.advance(step_ms).unwrap();
        }
        let s = w.snapshot_of::<DimState>(SYS_SURFACE).unwrap().1.clone();
        let c = w.snapshot_of::<DimState>(SYS_CINDER).unwrap().1.clone();
        (w.digest(), s, c)
    };
    let baseline = run(50, 1);
    for (step_ms, threads) in [(100, 1), (250, 1), (1000, 1), (50, 2), (250, 2)] {
        assert_eq!(run(step_ms, threads), baseline);
    }
}

#[test]
fn far_64bit_coord_round_trips_deterministically_through_save() {
    let far_a: [Coord; 3] = [1_000_000_000_000, -500_000_000_000, 2_500_000_000_000];
    let far_b: [Coord; 3] = [Coord::MIN + 1024, 64, Coord::MAX - 1024];
    let grid = RegionGrid::default();
    let ra = grid.of_block(BlockPos::new(far_a[0], far_a[1], far_a[2]));
    let rb = grid.of_block(BlockPos::new(far_b[0], far_b[1], far_b[2]));
    assert_ne!(ra, rb);

    let mut w = build_world(&[DIM_SURFACE, DIM_CINDER, DIM_VAULT], 50, 1);
    submit_anchor(&mut w, SYS_SURFACE, 1, 1, 101, far_a);
    submit_anchor(&mut w, SYS_CINDER, 1, 2, 202, far_b);
    w.advance(400).unwrap();
    let digest_before = w.digest();

    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut restored = build_world(&[DIM_SURFACE, DIM_CINDER, DIM_VAULT], 50, 1);
    restored.load(&mut store).unwrap();
    assert_eq!(restored.digest(), digest_before);
    let snap_s = restored.snapshot_of::<DimState>(SYS_SURFACE).unwrap().1;
    let snap_c = restored.snapshot_of::<DimState>(SYS_CINDER).unwrap().1;
    assert_eq!(snap_s.anchors.get(&101), Some(&far_a));
    assert_eq!(snap_c.anchors.get(&202), Some(&far_b));
}
