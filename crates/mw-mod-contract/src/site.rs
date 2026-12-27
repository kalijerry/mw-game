//! 三种方块的归属，和按游戏时间推进。

use std::collections::{BTreeMap, BTreeSet};

use mw_contract::{Board, Book, Depot, OfficeView, Pos, SiteView};
use mw_megaproject::{Lines, Services};
use mw_world::{gap_sq, BlockId, BlockPos, BlockRegistry};
use serde::{Deserialize, Serialize};

/// 检测台离合同台最远多少格（水平，暂定）。
pub const BENCH_REACH: i32 = 6;
/// 工地台旁多少格以内有水算临水（暂定）。
pub const WATER_REACH: i32 = 6;
/// 合同台和工地台每秒用多少电（暂定）。
pub const DESK_POWER: u64 = 20;
/// 一座检测台每秒用多少电（暂定）。
pub const BENCH_POWER: u64 = 60;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Seen {
    pub desks: BTreeSet<Pos>,
    pub benches: BTreeSet<Pos>,
    pub sites: BTreeSet<Pos>,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    version: u32,
    board: Board,
    seen: Seen,
    #[serde(default)]
    lines: Lines,
}

/// 一个世界里的全部工程合同。
#[derive(Clone, Debug, Default)]
pub struct ContractSite {
    pub(crate) book: Book,
    pub(crate) board: Board,
    pub(crate) seen: Seen,
    services: Services,
    lines: Lines,
    pub(crate) desk_blocks: BTreeSet<BlockId>,
    pub(crate) bench_blocks: BTreeSet<BlockId>,
    /// 工地台各朝向的方块，和朝向编号。
    pub(crate) site_blocks: BTreeMap<BlockId, u8>,
    pub(crate) water: BTreeSet<BlockId>,
    /// 大件通道里允许有的方块：空气和钢轨。
    pub(crate) passable: BTreeSet<BlockId>,
}

pub(crate) fn key(p: BlockPos) -> Pos {
    [p.x, p.y, p.z]
}

pub(crate) fn at(p: Pos) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

impl ContractSite {
    /// 按方块表认出三种方块和水；名字不带 `base:`，没有的就认不出。
    pub fn new(book: Book, blocks: &dyn BlockRegistry, names: [&str; 3]) -> Self {
        let turns = |name: &str| {
            let first = blocks.lookup(&format!("base:{name}"));
            first.into_iter().flat_map(|first| {
                let n = blocks.state(first).map_or(1, |s| s.kind.variants());
                (0..n).map(move |i| (BlockId(first.0 + u32::from(i)), i % 4))
            })
        };
        let [desk, bench, site] = names;
        Self {
            book,
            services: Services::parse(mw_content::CONTRACT_SERVICES).unwrap_or_default(),
            desk_blocks: turns(desk).map(|t| t.0).collect(),
            bench_blocks: turns(bench).map(|t| t.0).collect(),
            site_blocks: turns(site).collect(),
            water: turns("water").map(|t| t.0).collect(),
            passable: turns("air").chain(turns("rail")).map(|t| t.0).collect(),
            ..Self::default()
        }
    }

    /// 合同清单。
    pub fn book(&self) -> &Book {
        &self.book
    }

    /// 每张合同台分到几座检测台：检测台归最近的合同台。
    pub(crate) fn assign_benches(&mut self) {
        let mut count: BTreeMap<Pos, u8> = self.seen.desks.iter().map(|d| (*d, 0)).collect();
        let reach = i64::from(BENCH_REACH).pow(2);
        for &bench in &self.seen.benches {
            let far = |d: &Pos| gap_sq(d[0], bench[0]) + gap_sq(d[2], bench[2]);
            let near = self.seen.desks.iter().map(|d| (far(d), *d)).min();
            if let Some((_, desk)) = near.filter(|n| n.0 <= reach) {
                let n = count.entry(desk).or_default();
                *n = n.saturating_add(1);
            }
        }
        for (desk, n) in count {
            self.board.set_benches(desk, n);
        }
    }

    /// 每张合同台和工地台每秒要多少电。
    pub fn demands(&self) -> Vec<(BlockPos, u64)> {
        let offices = self.board.offices();
        let offices = offices.map(|(p, n)| (at(p), DESK_POWER + u64::from(n) * BENCH_POWER));
        offices
            .chain(self.board.sites().map(|p| (at(p), DESK_POWER)))
            .collect()
    }

    /// 告诉某张台子这一段电够不够。
    pub fn set_power(&mut self, desk: BlockPos, on: bool) {
        self.board.set_power(key(desk), on);
    }

    /// 按游戏时间推进。
    pub fn advance(&mut self, ms: u64, depot: &mut dyn Depot) {
        self.board.advance(&self.book, ms, depot);
        self.lines.advance(&self.services, &self.board, ms, depot);
    }

    /// `desk` 处合同台的现状。
    pub fn office_view(&self, desk: BlockPos) -> Option<OfficeView> {
        self.board.office_view(&self.book, key(desk))
    }

    /// `desk` 处工地台的现状。
    pub fn site_view(&self, desk: BlockPos) -> Option<SiteView> {
        self.board.site_view(&self.book, key(desk))
    }

    /// 按下合同台页面上的按钮（`contract_…` 开头）；按不了返回假。
    pub fn press(&mut self, desk: BlockPos, button: &str) -> bool {
        let at = key(desk);
        let (verb, arg) = button.split_once(':').unwrap_or((button, ""));
        let (book, board) = (&self.book, &mut self.board);
        match verb {
            "contract_next" => board.next(book, at),
            "contract_take" => board.take(book, at, arg),
            "contract_cancel" => board.cancel(at),
            "contract_spec" => board.cycle_spec(book, at, arg),
            "contract_sample" => board.sample(book, at, arg),
            "contract_swap" => board.swap(book, at, arg),
            // 人由联机服务端送过去，这里只认这次按得成。
            "contract_ride" => Lines::ride(&self.services, board, at).is_some(),
            _ => false,
        }
    }

    /// 那里有没有这个按钮。只看合同台是否存在和按钮是否认得，崩溃重放时不受供电等现状影响。
    pub fn pressable(&self, desk: BlockPos, button: &str) -> bool {
        let verb = button.split(':').next().unwrap_or_default();
        self.seen.desks.contains(&key(desk))
            && matches!(
                verb,
                "contract_next"
                    | "contract_take"
                    | "contract_cancel"
                    | "contract_spec"
                    | "contract_sample"
                    | "contract_swap"
            )
            || verb == "contract_ride" && self.ride(desk).is_some()
    }

    /// 站在 `desk` 旁能乘建成的干线到哪：项目名和另一端台子。
    pub fn ride(&self, desk: BlockPos) -> Option<(String, BlockPos)> {
        Lines::ride(&self.services, &self.board, key(desk)).map(|(id, to)| (id, at(to)))
    }

    /// 等着长出来的方块。
    pub fn builds(&self) -> impl Iterator<Item = (BlockPos, &str)> + '_ {
        let all = self.board.builds().iter();
        all.map(|(p, name)| (at(*p), name.as_str()))
    }

    /// 宿主处理过了这些格子。
    pub fn built(&mut self, cells: &[BlockPos]) {
        let cells: Vec<Pos> = cells.iter().map(|p| key(*p)).collect();
        self.board.built(&cells);
    }

    /// 取走上次以来的进展。
    pub fn take_milestones(&mut self) -> Vec<String> {
        self.board.take_milestones()
    }

    /// 存档。
    pub fn save(&self) -> Vec<u8> {
        let saved = Saved {
            version: 1,
            board: self.board.clone(),
            seen: self.seen.clone(),
            lines: self.lines.clone(),
        };
        serde_json::to_vec(&saved).unwrap_or_default()
    }

    /// 读档。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let saved: Saved = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if saved.version != 1 {
            return Err(format!("不认识的合同存档版本 {}", saved.version));
        }
        (self.board, self.seen, self.lines) = (saved.board, saved.seen, saved.lines);
        Ok(())
    }
}
