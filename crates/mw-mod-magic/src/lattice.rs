//! 元胞阵核站点：核上方一格的 13×13 平面就是阵面，活格是真方块。
//!
//! 每代先读整个阵面（玩家摆上或挖掉的活格从这里进入阵面），按
//! `mw-magic::magic_flower_mana_network_later::Lattice` 演化一代，再把出生和死亡写回世界。
//! 阵面有未加载的格子时这一代不演化。出生、存活邻居数和每代时长设计未给，暂定待平衡。
//!
//! 站点命令：`world 编号 方块名…`、`done 编号 0|1`、`burned 毫单位`（电网用掉的能量）。

use mw_magic::magic_flower_mana_network_later::{Lattice, LATTICE_SIDE, MATURE_GEN};
use mw_runtime::sites::power_link::Generates;
use mw_runtime::sites::world_link::{Outbox, WorldRequest, WorldRequests, MAX_PENDING, MAX_READ};
use mw_runtime::sites::{parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const LATTICE_ID: &str = "base:lattice_core_site";
/// 活格方块名。
pub const CELL_BLOCK: &str = "base:lattice_cell";
/// 每代时长（游戏毫秒），暂定。
pub const GEN_MS: u64 = 5000;
/// 出生与存活的邻居数，暂定。
const BIRTH: [usize; 1] = [3];
const SURVIVE: [usize; 2] = [2, 3];
/// 阵核最多存的能量（毫单位），暂定。
const STORE_MU: u64 = 4_000_000;
/// 最大功率（单位/秒），暂定。
const OUTPUT: u64 = 64;
const SIDE: i32 = LATTICE_SIDE as i32;
const CELLS: usize = LATTICE_SIDE * LATTICE_SIDE;
/// 本轮读到的格子状态。
const UNKNOWN: u8 = 0;
const EMPTY: u8 = 1;
const LIVE: u8 = 2;

/// 元胞阵核的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatticeView {
    /// 已演化的代数。
    pub generation: u32,
    /// 活格数。
    pub cells: u32,
    /// 满代、正在产能的活格数。
    pub mature: u32,
    /// 存着的能量（毫单位）。
    pub stored_mu: u64,
    requests: Vec<WorldRequest>,
}

impl Generates for LatticeView {
    fn offer_mu(&self) -> u64 {
        self.stored_mu
    }

    fn max_output(&self) -> u64 {
        OUTPUT
    }

    fn crowd(&self) -> Option<&'static str> {
        None
    }
}

impl WorldRequests for LatticeView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

/// 一座元胞阵核。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatticeCore {
    lattice: Lattice,
    generation: u32,
    stored_mu: u64,
    /// 本轮读阵面的结果，下标 `z * 13 + x`。
    seen: [u8; CELLS],
    /// 还没排进请求箱的写入：格子下标与是否出生。
    queue: Vec<(u8, bool)>,
    out: Outbox,
}

/// 阵面格子相对阵核的偏移。
fn offset(i: usize) -> [i32; 3] {
    let (x, z) = ((i % LATTICE_SIDE) as i32, (i / LATTICE_SIDE) as i32);
    [x - SIDE / 2, 1, z - SIDE / 2]
}

fn index([x, y, z]: [i32; 3]) -> Option<usize> {
    let (x, z) = (x + SIDE / 2, z + SIDE / 2);
    (y == 1 && (0..SIDE).contains(&x) && (0..SIDE).contains(&z)).then(|| (z * SIDE + x) as usize)
}

impl LatticeCore {
    fn new() -> Self {
        Self {
            lattice: Lattice::new(&BIRTH, &SURVIVE),
            generation: 0,
            stored_mu: 0,
            seen: [UNKNOWN; CELLS],
            queue: Vec::new(),
            out: Outbox::default(),
        }
    }

    /// 上一代写完才读下一代。
    fn look(&mut self) {
        if !self.out.pending().is_empty() || !self.queue.is_empty() {
            return;
        }
        self.seen = [UNKNOWN; CELLS];
        let all: Vec<usize> = (0..CELLS).collect();
        for part in all.chunks(MAX_READ) {
            let _ = self.out.read(part.iter().map(|&i| offset(i)).collect());
        }
    }

    fn read(&mut self, args: &[&str]) -> Result<(), String> {
        let (offsets, names) = self.out.take_read(args)?;
        for (at, name) in offsets.into_iter().zip(names) {
            let i = index(at).ok_or("读请求超出阵面")?;
            self.seen[i] = match name.as_str() {
                "?" => UNKNOWN,
                CELL_BLOCK => LIVE,
                _ => EMPTY,
            };
        }
        if self.out.pending().is_empty() && !self.seen.contains(&UNKNOWN) {
            self.evolve();
        }
        Ok(())
    }

    fn evolve(&mut self) {
        for (i, &s) in self.seen.iter().enumerate() {
            let (x, y) = (i % LATTICE_SIDE, i / LATTICE_SIDE);
            match (s == LIVE, self.lattice.alive(x, y)) {
                (true, false) => {
                    self.lattice.place(x, y);
                }
                (false, true) => self.lattice.set_age(x, y, 0),
                _ => {}
            }
        }
        if self.lattice.count() == 0 {
            return;
        }
        let energy = self.lattice.step();
        self.generation = self.generation.saturating_add(1);
        self.stored_mu = (self.stored_mu + energy * 1000).min(STORE_MU);
        // 先死后生；队尾先出，所以出生排在前面。
        let changed: Vec<(u8, bool)> = [true, false]
            .into_iter()
            .flat_map(|born| (0..CELLS).map(move |i| (i, born)))
            .filter(|&(i, born)| {
                let live = self.lattice.alive(i % LATTICE_SIDE, i / LATTICE_SIDE);
                live == born && (self.seen[i] == LIVE) != born
            })
            .map(|(i, born)| (i as u8, born))
            .collect();
        self.queue = changed;
        self.feed();
    }

    fn feed(&mut self) {
        while self.out.pending().len() < MAX_PENDING {
            let Some((i, born)) = self.queue.pop() else {
                return;
            };
            let (block, expect) = if born {
                (CELL_BLOCK, "base:air")
            } else {
                ("base:air", CELL_BLOCK)
            };
            let _ = self.out.write(offset(usize::from(i)), block, Some(expect));
        }
    }
}

impl Site for LatticeCore {
    const ID: &'static str = LATTICE_ID;
    type View = LatticeView;

    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("元胞阵核放置不带参数".into());
        }
        Ok(Self::new())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("world", _) => self.read(args)?,
            ("done", _) => {
                self.out.take_write(args)?;
                self.feed();
            }
            ("burned", [mu]) => {
                let mu: u64 = parse(mu)?;
                self.stored_mu = self.stored_mu.checked_sub(mu).ok_or("能量不足")?;
            }
            _ => return Err("不认识的操作或参数".into()),
        }
        Ok(Vec::new())
    }

    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        NonZeroU64::new(GEN_MS - now % GEN_MS)
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        if from / GEN_MS == to / GEN_MS {
            return false;
        }
        self.look();
        true
    }

    fn view(&self) -> LatticeView {
        let ages = (0..CELLS).map(|i| self.lattice.age(i % LATTICE_SIDE, i / LATTICE_SIDE));
        LatticeView {
            generation: self.generation,
            cells: ages.clone().filter(|&a| a > 0).count() as u32,
            mature: ages.filter(|&a| a >= MATURE_GEN).count() as u32,
            stored_mu: self.stored_mu,
            requests: self.out.pending().to_vec(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![1];
        out.extend(self.generation.to_le_bytes());
        out.extend(self.stored_mu.to_le_bytes());
        // 超过成熟代数的年龄没有区别，存档里截到成熟代数。
        out.extend((0..CELLS).map(|i| {
            let age = self.lattice.age(i % LATTICE_SIDE, i / LATTICE_SIDE);
            age.min(MATURE_GEN) as u8
        }));
        out.extend(self.seen);
        out.push(self.queue.len() as u8);
        for &(i, born) in &self.queue {
            out.extend([i, u8::from(born)]);
        }
        self.out.encode_into(&mut out);
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "元胞阵核存档无效";
        let [1, rest @ ..] = bytes else {
            return Err(BAD.into());
        };
        let (generation, rest) = rest.split_first_chunk::<4>().ok_or(BAD)?;
        let (stored, rest) = rest.split_first_chunk::<8>().ok_or(BAD)?;
        let (ages, rest) = rest.split_first_chunk::<CELLS>().ok_or(BAD)?;
        let (seen, rest) = rest.split_first_chunk::<CELLS>().ok_or(BAD)?;
        let (&n, rest) = rest.split_first().ok_or(BAD)?;
        let (queue, mut tail) = rest.split_at_checked(usize::from(n) * 2).ok_or(BAD)?;
        let mut core = Self::new();
        core.generation = u32::from_le_bytes(*generation);
        core.stored_mu = u64::from_le_bytes(*stored);
        for (i, &a) in ages.iter().enumerate() {
            core.lattice
                .set_age(i % LATTICE_SIDE, i / LATTICE_SIDE, u32::from(a));
        }
        core.seen = *seen;
        for pair in queue.chunks_exact(2) {
            let born = pair[1] == 1;
            if usize::from(pair[0]) >= CELLS || pair[1] > 1 {
                return Err(BAD.into());
            }
            core.queue.push((pair[0], born));
        }
        core.out = Outbox::decode_from(&mut tail)?;
        let bad_age = ages.iter().any(|&a| u32::from(a) > MATURE_GEN);
        if !tail.is_empty() || bad_age || seen.iter().any(|&s| s > LIVE) {
            return Err(BAD.into());
        }
        if core.stored_mu > STORE_MU {
            return Err(BAD.into());
        }
        Ok(core)
    }
}
