//! 区域封存：把一块立方区域里的方块整体收进一个封存件，之后在别处放回。
//!
//! 方块按名称记，换了方块表也不会错位。封存和放回都是整体成败：任何一格不满足条件
//! 就一格都不动，并说清是哪一格、为什么。

use std::collections::BTreeMap;

use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, AIR, UNBREAKABLE};

/// 区域封存盘的边长：1 至 3 级。
pub fn edge_of(tier: u8) -> Option<u32> {
    match tier {
        1 => Some(4),
        2 => Some(10),
        3 => Some(24),
        _ => None,
    }
}

/// 封存失败或放回失败的原因，带第一处出问题的位置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpatialError {
    /// 封存盘级别不存在。
    NoSuchTier,
    /// 区域里有还没加载的区块。
    NotLoaded(BlockPos),
    /// 区域里没有任何方块。
    Empty,
    /// 这个方块不能封存：不可破坏、流体，或调用方禁止（带有自己状态的设备）。
    Forbidden(BlockPos),
    /// 放回的位置被占了。
    Occupied(BlockPos),
}

/// 封存下来的一块区域。格子按 x、y、z 顺序排，0 是空气，其余是 `names` 的序号加一。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capsule {
    /// 封存立方区域的边长（格）。
    pub edge: u32,
    /// 区域内用到的方块名称表，序号从 1 开始被 `cells` 引用。
    pub names: Vec<String>,
    /// 按 x、y、z 顺序排列的格子编号，`0` 表示空气。
    pub cells: Vec<u16>,
}

fn at(edge: u32, x: u32, y: u32, z: u32) -> usize {
    ((x * edge + y) * edge + z) as usize
}

impl Capsule {
    /// 封存的非空气方块数。
    pub fn blocks(&self) -> usize {
        self.cells.iter().filter(|&&c| c != 0).count()
    }

    /// 算出封存 `origin` 起、边长为 `tier` 对应值的区域会得到什么，不改世界。
    /// `name_at` 给出一格的方块名（空气为 `Some(None)`，未加载为 `None`），`sealable` 说哪些方块能封存。
    /// 返回封存件和要清空的格子。
    pub fn plan_seal(
        origin: BlockPos,
        tier: u8,
        name_at: &dyn Fn(BlockPos) -> Option<Option<String>>,
        sealable: &dyn Fn(&str) -> bool,
    ) -> Result<(Capsule, Vec<BlockPos>), SpatialError> {
        let edge = edge_of(tier).ok_or(SpatialError::NoSuchTier)?;
        let mut names: Vec<String> = Vec::new();
        let mut index: BTreeMap<String, u16> = BTreeMap::new();
        let mut cells = vec![0u16; (edge * edge * edge) as usize];
        let mut taken = Vec::new();
        for x in 0..edge {
            for y in 0..edge {
                for z in 0..edge {
                    let pos = origin.offset([x as i32, y as i32, z as i32]);
                    let Some(name) = name_at(pos).ok_or(SpatialError::NotLoaded(pos))? else {
                        continue;
                    };
                    if !sealable(&name) {
                        return Err(SpatialError::Forbidden(pos));
                    }
                    let n = *index.entry(name).or_insert_with_key(|name| {
                        names.push(name.clone());
                        names.len() as u16
                    });
                    cells[at(edge, x, y, z)] = n;
                    taken.push(pos);
                }
            }
        }
        if names.is_empty() {
            return Err(SpatialError::Empty);
        }
        Ok((Capsule { edge, names, cells }, taken))
    }

    /// 算出在 `origin` 起的区域放回要写哪些格子，不改世界。目标格必须已加载、是空气。
    pub fn plan_unseal(
        &self,
        origin: BlockPos,
        name_at: &dyn Fn(BlockPos) -> Option<Option<String>>,
    ) -> Result<Vec<(BlockPos, &str)>, SpatialError> {
        let e = self.edge;
        let mut out = Vec::new();
        for x in 0..e {
            for y in 0..e {
                for z in 0..e {
                    let c = self.cells[at(e, x, y, z)];
                    if c == 0 {
                        continue;
                    }
                    let p = origin.offset([x as i32, y as i32, z as i32]);
                    match name_at(p) {
                        None => return Err(SpatialError::NotLoaded(p)),
                        Some(Some(_)) => return Err(SpatialError::Occupied(p)),
                        Some(None) => out.push((p, self.names[usize::from(c) - 1].as_str())),
                    }
                }
            }
        }
        Ok(out)
    }

    /// 封存 `origin` 起、边长为 `tier` 对应值的区域，收走的方块从世界里清掉。
    /// `forbid` 说哪些方块不能封存。
    pub fn seal(
        world: &mut World,
        reg: &dyn BlockRegistry,
        origin: BlockPos,
        tier: u8,
        forbid: &dyn Fn(BlockId) -> bool,
    ) -> Result<Capsule, SpatialError> {
        let (capsule, taken) = Self::plan_seal(origin, tier, &|p| named(world, reg, p), &|name| {
            reg.lookup(name).is_some_and(|id| {
                let liquid = reg.def(id).is_none_or(|d| d.liquid);
                !liquid && reg.break_ms(id) != UNBREAKABLE && !forbid(id)
            })
        })?;
        for pos in taken {
            world.set_block(pos, AIR);
        }
        Ok(capsule)
    }

    /// 在 `origin` 起的区域放回。目标格必须已加载、是空气；名称在方块表里查不到的方块跳过，
    /// 返回跳过的个数。
    pub fn unseal(
        &self,
        world: &mut World,
        reg: &dyn BlockRegistry,
        origin: BlockPos,
    ) -> Result<usize, SpatialError> {
        let writes = self.plan_unseal(origin, &|p| named(world, reg, p))?;
        let mut skipped = 0;
        for (pos, name) in writes {
            match reg.lookup(name) {
                Some(id) => {
                    world.set_block(pos, id);
                }
                None => skipped += 1,
            }
        }
        Ok(skipped)
    }
}

/// 一格的方块名；查不到定义的方块给空名，任何判定都不会认它能封存。
fn named(world: &World, reg: &dyn BlockRegistry, pos: BlockPos) -> Option<Option<String>> {
    let id = world.block(pos)?;
    Some((id != AIR).then(|| reg.def(id).map(|d| d.name.clone()).unwrap_or_default()))
}
