//! 野外动物群：按世界种子从区块列里挑少数几列，首次装载到地表时放一小群。
//! 牲畜只站草地；野生动物按列中心的生态挑种类（规则在 `mw_fauna`）。
//! 放过的区块列记进养殖状态，重新装载不会再放。

use crate::coords;
use crate::host::{Cell, PastureHost, PenPos};
use crate::pasture::PASTURE_SPECIES;
use mw_genome::{Dec, Enc};
use mw_runtime::{coord, hash_bits, Coord};
use mw_world::{ChunkPos, CHUNK_SIZE};
use std::collections::BTreeSet;

/// 平均每这么多个区块列有一群野生牲畜。
const HERD_ONE_IN: u64 = 48;
/// 一群的只数，够直接配对繁殖。
const HERD_SIZE: usize = 2;
/// 正在模拟的野生动物上限，配合远处降频推进与压测实测从 64 放宽到 512。
pub const MAX_ACTIVE_WILD: usize = 512;

/// 已经放过牲畜群的区块列。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Herds {
    placed: BTreeSet<(Coord, Coord)>,
}

/// 区块列的确定性散列。
fn mix(seed: u64, x: Coord, z: Coord) -> u64 {
    let mut h = seed ^ 0x9e37_79b9_7f4a_7c15;
    for v in [x, z] {
        h ^= u64::from(hash_bits(v));
        h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h ^= h >> 31;
    }
    h
}

/// 该区块列是否有牲畜群；有则返回物种名。
pub fn herd_species(seed: u64, x: Coord, z: Coord) -> Option<&'static str> {
    let h = mix(seed, x, z);
    (h % HERD_ONE_IN == 0).then(|| PASTURE_SPECIES[(h >> 32) as usize % PASTURE_SPECIES.len()])
}

/// 这一列的群：物种、只数，和是不是野生动物。
fn herd_of(seed: u64, x: Coord, z: Coord) -> Option<(&'static str, usize, bool)> {
    if let Some(species) = herd_species(seed, x, z) {
        return Some((species, HERD_SIZE, false));
    }
    if !mw_fauna::roll(mix(seed, x, z)) {
        return None;
    }
    let mid = |c: Coord| c * coord(CHUNK_SIZE) + coord(CHUNK_SIZE / 2);
    let found = mw_fauna::herd_at(seed, mid(x), mid(z), mix(seed, x, z));
    found.map(|a| (a.kind.as_str(), a.herd, true))
}

/// 区块内可站立的地面：脚下合适、上面 `clear` 格空着（上方区块未装载按空处理）。
fn grounds(
    chunk: ChunkPos,
    host: &dyn PastureHost,
    (count, wild, clear): (usize, bool, i32),
) -> Vec<PenPos> {
    let floor = |p: PenPos| match wild {
        true => host.wild_ground(p),
        false => host.cell(p) == Some(Cell::Grass),
    };
    let base = [chunk.x, chunk.y, chunk.z].map(|c| c * coord(CHUNK_SIZE));
    let open = |p: PenPos| host.cell(p).is_none_or(|c| c == Cell::Open);
    let mut out = Vec::new();
    // 隔一列取样，牲畜之间不叠在一起。
    for x in (1..CHUNK_SIZE).step_by(2) {
        for z in (1..CHUNK_SIZE).step_by(2) {
            for y in (0..CHUNK_SIZE).rev() {
                let p = [base[0] + coord(x), base[1] + coord(y), base[2] + coord(z)];
                if floor(p) && (1..=clear).all(|up| open([p[0], p[1] + coord(up), p[2]])) {
                    if out.len() == count {
                        return out;
                    }
                    out.push(p);
                    break;
                }
            }
        }
    }
    out
}

/// 现在正在模拟的野生动物数。
fn active_wild(host: &dyn PastureHost) -> usize {
    let strays = host.strays();
    let wild = |s: &&crate::host::Stray| mw_fauna::animal(&s.species).is_some();
    strays.iter().filter(wild).count()
}

/// 脚下方块上面要空几格：至少两格，高个子按身高向上取整。
fn headroom(species: &str) -> i32 {
    mw_fauna::animal(species).map_or(2, |a| ((a.height_mm + 999) / 1_000).max(2))
}

impl Herds {
    /// 检查刚装载的区块，该有牲畜群且还没放过就放。
    pub fn populate(&mut self, chunks: &BTreeSet<ChunkPos>, host: &mut dyn PastureHost) {
        let seed = host.seed();
        let mut wild_count = None;
        for &chunk in chunks {
            let column = (chunk.x, chunk.z);
            let Some((species, count, wild)) = herd_of(seed, chunk.x, chunk.z) else {
                continue;
            };
            if self.placed.contains(&column) {
                continue;
            }
            // 到上限的列不记为放过，下次装载时再试。
            let mut room = usize::MAX;
            if wild {
                let active = *wild_count.get_or_insert_with(|| active_wild(host));
                room = MAX_ACTIVE_WILD.saturating_sub(active);
            }
            let want = (count.min(room), wild, headroom(species));
            for p in grounds(chunk, host, want) {
                let pos_mm = [p[0] * 1_000 + 500, (p[1] + 1) * 1_000, p[2] * 1_000 + 500];
                if host.spawn(species, pos_mm).is_some() {
                    self.placed.insert(column);
                    if let Some(n) = wild_count.as_mut().filter(|_| wild) {
                        *n += 1;
                    }
                }
            }
        }
    }

    pub(crate) fn encode(&self, e: &mut Enc) {
        e.u32(self.placed.len() as u32);
        for &(x, z) in &self.placed {
            // 先 z 后 x：32 位时与旧格式的 `x << 32 | z` 逐字节相同。
            coords::put(e, z);
            coords::put(e, x);
        }
    }

    pub(crate) fn decode(d: &mut Dec<'_>) -> Result<Self, String> {
        let mut placed = BTreeSet::new();
        for _ in 0..d.u32()? {
            let z = coords::take(d)?;
            placed.insert((coords::take(d)?, z));
        }
        Ok(Self { placed })
    }
}
