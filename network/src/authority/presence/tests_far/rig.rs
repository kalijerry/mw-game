//! 远处场景的公共布置：走授权文件开区域、铺地面、进服和走动。
use super::super::*;
use crate::authority::block_table::BlockTable;
use crate::authority::drop_field::ServerDropField;
use crate::authority::drop_space::ServerSpaceDrops;
use crate::authority::{pack_wire, AuthorityGrants, TerrainModule};
use crate::dimension::DimScope;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_world::{coord, BlockId, Chunk, ChunkPos, Coord, LocalPos, NameTable};
use std::sync::Arc;

pub(super) const ME: PlayerId = PlayerId(1);
pub(super) const YOU: PlayerId = PlayerId(2);
pub(super) const STONE: BlockId = BlockId(1);

pub(super) fn ticket(who: PlayerId) -> [u8; 32] {
    [who.0 as u8; 32]
}

/// 一处场景：以区块 `(at, 0, -at)` 的原点为本地原点。
pub(super) struct Site {
    pub(super) st: AuthorityState,
    pub(super) home: ChunkPos,
    pub(super) origin: [Coord; 3],
    /// 每名玩家的租约与已发序号。
    leases: BTreeMap<PlayerId, (u64, u64)>,
}

/// 授权文件里两名玩家只登记出生区块，其余靠前后左右各 `REACH` 区块的区域规则。
const REACH: Coord = 12;

fn grants(home: ChunkPos) -> Result<AuthorityGrants> {
    use std::fmt::Write;
    let dir = tempfile::tempdir()?;
    let mut text = String::from("revision 1\n");
    let (x, z) = (home.x, home.z);
    let (x0, x1, z0, z1) = (x - REACH, x + REACH, z - REACH, z + REACH);
    for who in [ME, YOU] {
        for b in hash_ticket(&ticket(who)) {
            write!(text, "{b:02x}")?;
        }
        writeln!(text, " {} 1 {x} 0 {z}", who.0)?;
        writeln!(text, "region {} edit {x0} -2 {z0} {x1} 2 {z1}", who.0)?;
    }
    let file = dir.path().join("access");
    std::fs::write(&file, text)?;
    Ok(AuthorityGrants::from_access_file(&file)?.1)
}

/// `home` 和周围一圈区块都铺一层石头地面（本地 `y = 0`），`walls` 是另外加的本地石块。
/// 世界出生点记在本地 `(1, 0, 1)` 那块地面上。
pub(super) fn site(at: Coord, walls: &[[u8; 3]]) -> Result<Site> {
    let home = ChunkPos::new(at, 0, -at);
    let mut chunks = BTreeMap::new();
    for dx in -1..=1 {
        for dz in -1..=1 {
            let mut chunk = Chunk::default();
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set(LocalPos::new(x, 0, z), STONE);
                }
            }
            chunks.insert(
                ChunkPos::new(home.x + coord(dx), 0, home.z + coord(dz)),
                chunk,
            );
        }
    }
    for &[x, y, z] in walls {
        let chunk = chunks.get_mut(&home).unwrap();
        chunk.set(LocalPos::new(x, y, z), STONE);
    }
    let names = ["base:air", "base:stone"].map(String::from).to_vec();
    let names = Arc::new(NameTable::from_names(names));
    let table = Arc::new(BlockTable::build(
        names.names(),
        &mw_sandbox::builtin().unwrap().0,
    )?);
    let field = ServerDropField::with_table(Arc::clone(&table));
    let space_drops = ServerSpaceDrops::default();
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*names).clone(), chunks));
    pack_wire::add_drops_with_field(
        &mut modules,
        None,
        &names,
        None,
        Arc::new(field.clone()),
        Arc::new(space_drops.clone()),
        mw_mod_drops::SimGate::new(),
    );
    let mut st = AuthorityState::for_test(
        modules.build(WorldConfig::default()).unwrap(),
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.catalog.block_table = table;
    st.drop_field = field;
    st.space_drops = space_drops;
    st.sync_drop_fields();
    st.grants = grants(home)?;
    let corner = home.origin();
    let origin = [corner.x, corner.y, corner.z];
    let [x, _, z] = origin.map(i128::from);
    st.server.spawn = Some([(x + 1) as i64, 0, (z + 1) as i64]);
    Ok(Site {
        st,
        home,
        origin,
        leases: Default::default(),
    })
}

impl Site {
    /// 本地格子换成世界格子。
    pub(super) fn cell(&self, local: [i32; 3]) -> [Coord; 3] {
        mw_coord::shift(self.origin, local)
    }

    /// 本地位置换成世界位置。
    pub(super) fn world(&self, local: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| self.origin[i] as f64 + local[i])
    }

    /// 世界位置换成本地位置。
    pub(super) fn local(&self, world: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| world[i] - self.origin[i] as f64)
    }

    fn send(&mut self, who: PlayerId, pose: Option<PlayerPose>) -> Result<Presence> {
        let (lease, sequence) = self.leases.get_mut(&who).unwrap();
        *sequence += 1;
        let input = PlayerMove {
            lease: *lease,
            sequence: *sequence,
            pose,
        };
        self.st
            .update_presence(&ticket(who), &DimScope::main(), input)
    }

    /// 进服并报一次落点，返回本地脚底位置。
    pub(super) fn join(&mut self, who: PlayerId) -> Result<[f64; 3]> {
        let scope = DimScope::main();
        let first = PlayerMove::default();
        let join = self.st.update_presence(&ticket(who), &scope, first)?;
        self.leases.insert(who, (join.lease, 0));
        let reply = self.send(who, Some(join.pose))?;
        Ok(self.local(reply.pose.feet))
    }

    /// 过 200 毫秒后报告走到了本地位置 `to`，返回服务端的回复。
    pub(super) fn step(&mut self, who: PlayerId, to: [f64; 3]) -> Result<Presence> {
        self.wait(200)?;
        let pose = PlayerPose {
            feet: self.world(to),
            ..Default::default()
        };
        self.send(who, Some(pose))
    }

    /// 原样带上给定位姿上报一次。
    pub(super) fn report(&mut self, who: PlayerId, pose: PlayerPose) -> Result<Presence> {
        self.send(who, Some(pose))
    }

    /// 离开。
    pub(super) fn leave(&mut self, who: PlayerId) -> Result<()> {
        self.send(who, None)?;
        self.leases.remove(&who);
        Ok(())
    }

    pub(super) fn wait(&mut self, ms: u64) -> Result<()> {
        let next = self.st.world.now_ms() + ms;
        while self.st.world.now_ms() < next {
            self.st.step_world()?;
        }
        Ok(())
    }
}
