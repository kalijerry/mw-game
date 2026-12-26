//! 每帧选出要画的区块：剔除、按距离排序、直接生成批计划。各步复用自己的缓冲，稳定后不再分配。
//!
//! 顺序约定与 `batch` 里的参照排序相同：不透明按（页、近到远、坐标），半透明按（远到近、坐标）。
//! 只按距离排一次，不透明再按页分桶，半透明和玻璃边框单遍倒着读。
use super::batch::{BatchPlan, DrawIndexedIndirectArgs, PageRun};
use super::chunk_table::{ChunkTable, Sheets};
use super::facing::Facing;
use super::quads::{self, Sides};
use glam::{Mat4, Vec3, Vec4};

/// 由近到远的槽位表。每项高 32 位是距离平方的位模式，低 32 位是槽位号；
/// 非负浮点数的位模式与数值同序，可以直接当整数排。
#[derive(Default)]
pub(super) struct NearFar(Vec<u64>);

impl NearFar {
    /// 按到 `eye` 的距离排好 `slots`，等距时按区块坐标，保证结果与槽位分配无关。
    pub fn sort(&mut self, table: &ChunkTable, eye: Vec3, slots: impl Iterator<Item = u32>) {
        self.0.clear();
        self.0.extend(slots.map(|slot| {
            let d = distance_sq(table, slot, eye);
            u64::from(d.to_bits()) << 32 | u64::from(slot)
        }));
        self.0.sort_unstable();
        let keys = table.keys();
        for tie in self.0.chunk_by_mut(|a, b| a >> 32 == b >> 32) {
            if tie.len() > 1 {
                tie.sort_unstable_by_key(|&v| keys[v as u32 as usize]);
            }
        }
    }

    pub fn truncate(&mut self, len: usize) {
        self.0.truncate(len);
    }

    pub fn slots(&self) -> impl Iterator<Item = u32> + '_ {
        self.0.iter().map(|&v| v as u32)
    }
}

/// 网格最多伸出所在区块多少方块：最外层树叶的叶簇会越界，按区块方框剔除会在屏幕边缘缺一块。
pub(super) const OVERHANG: f32 = 1.;
/// 原点在 `origin` 的区块网格可能占到的范围。
pub(super) fn mesh_box(origin: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let f = |v: f32| v - OVERHANG;
    let g = |v: f32| v + 16. + OVERHANG;
    (origin.map(f), origin.map(g))
}
/// 预先折入区块外扩盒的视锥平面：对每个区块只需 `n·origin + w_bias >= 0`。
fn clip_planes(m: Mat4) -> [Vec4; 6] {
    let [r0, r1, r2, r3] = [m.row(0), m.row(1), m.row(2), m.row(3)];
    let (lo, hi) = (Vec3::splat(-OVERHANG), Vec3::splat(16. + OVERHANG));
    [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2].map(|p| {
        let inv = 1. / p.truncate().length().max(1e-12);
        let n = p.truncate() * inv;
        n.extend(p.w * inv + n.dot(Vec3::select(n.cmpge(Vec3::ZERO), hi, lo)))
    })
}
/// 区块中心到相机的距离平方。
#[inline]
pub(super) fn distance_sq(table: &ChunkTable, slot: u32, eye: Vec3) -> f32 {
    let o = table.origins()[slot as usize];
    (Vec3::new(o[0], o[1], o[2]) + Vec3::splat(8.)).distance_squared(eye)
}
/// 排不透明计划时复用的缓冲。
#[derive(Default)]
pub(super) struct Scratch {
    cmds: Vec<(u32, DrawIndexedIndirectArgs)>,
    heads: Vec<u32>,
}
/// 不透明计划：页号从小到大，页内由近到远。
pub(super) fn plan_opaque(
    table: &ChunkTable,
    order: &NearFar,
    facing: Facing,
    scratch: &mut Scratch,
    plan: &mut BatchPlan,
) {
    plan.clear();
    let Scratch { cmds, heads } = scratch;
    cmds.clear();
    heads.clear();
    for slot in order.slots() {
        let chunk = table.chunk(slot);
        let Some(part) = &chunk.opaque else { continue };
        let o = table.origins()[slot as usize];
        let origin = Vec3::new(o[0], o[1], o[2]);
        chunk.faces.spans(origin, facing, |span, sides| {
            let page = part.page as usize;
            if heads.len() <= page {
                heads.resize(page + 1, 0);
            }
            for cmd in quads::commands(part.base_vertex, span, sides, slot) {
                heads[page] += 1;
                cmds.push((part.page, cmd));
            }
        });
    }
    let mut first = 0;
    for (page, head) in heads.iter_mut().enumerate() {
        let count = std::mem::replace(head, first);
        if count > 0 {
            let run = PageRun {
                page: page as u32,
                first_cmd: first,
                cmd_count: count,
            };
            plan.runs.push(run);
        }
        first += count;
    }
    plan.cmds.resize(first as usize, Default::default());
    for (page, cmd) in cmds.iter() {
        let head = &mut heads[*page as usize];
        plan.cmds[*head as usize] = *cmd;
        *head += 1;
    }
}
/// 严格由远到近（等距按坐标升序）遍历可见半透明网格命令。
fn visit_translucent(
    table: &ChunkTable,
    order: &NearFar,
    mut emit: impl FnMut(u32, DrawIndexedIndirectArgs, Sheets),
) {
    for tie in order.0.chunk_by(|a, b| a >> 32 == b >> 32).rev() {
        for &packed in tie {
            let slot = packed as u32;
            let chunk = table.chunk(slot);
            if let Some(part) = &chunk.translucent {
                let all = 0..part.vertex_count / quads::CORNERS;
                quads::commands(part.base_vertex, all, Sides::Front, slot)
                    .for_each(|cmd| emit(part.page, cmd, chunk.sheets));
            }
        }
    }
}
/// 半透明计划：严格由远到近，等距的一组仍按坐标从小到大；只合并相邻的同页条目。
pub(super) fn plan_translucent(
    table: &ChunkTable,
    order: &NearFar,
    plan: &mut BatchPlan,
    wanted: impl Fn(Sheets) -> bool,
) {
    plan.clear();
    visit_translucent(table, order, |page, cmd, sheets| {
        if wanted(sheets) {
            plan.push(page, cmd);
        }
    });
}
/// 单遍生成半透明与玻璃边框两份批计划，严格由远到近、等距按坐标升序，只合并相邻同页条目。
pub(super) fn plan_translucent_pair(
    table: &ChunkTable,
    order: &NearFar,
    translucent: &mut BatchPlan,
    frames: &mut BatchPlan,
) {
    translucent.clear();
    frames.clear();
    visit_translucent(table, order, |page, cmd, sheets| {
        translucent.push(page, cmd);
        if sheets.clear {
            frames.push(page, cmd);
        }
    });
}
/// 本帧结果相对上一帧的变化。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    /// 计划与上一帧完全相同，显存里的内容也不用动。
    Same,
    /// 计划已重建，要重写间接绘制缓冲。
    Rebuilt,
}
/// 主画面的可见区块与两份批计划，跨帧保留。
#[derive(Default)]
pub(super) struct Selection {
    planned: Option<u64>,
    revision: u64,
    seen: Option<(u64, Mat4, Vec3)>,
    visible: Vec<u32>,
    empty_visible: Vec<u32>,
    next: Vec<u32>,
    order: NearFar,
    scratch: Scratch,
    pub opaque: BatchPlan,
    pub translucent: BatchPlan,
    pub frames: BatchPlan,
}
impl Selection {
    /// 可见区块数，含没有网格的空区块。
    pub fn len(&self) -> usize {
        self.visible.len() + self.empty_visible.len()
    }
    /// 可见区块里有哪些半透明方块。
    pub fn sheets(&self, table: &ChunkTable) -> Sheets {
        self.translucent
            .cmds
            .iter()
            .fold(Sheets::default(), |seen, cmd| {
                seen.or(table.chunk(cmd.first_instance).sheets)
            })
    }
    /// 画法切换后重新生成页段，仍可沿用视锥剔除与距离顺序。
    pub(super) fn invalidate_plan(&mut self) {
        self.planned = None;
    }

    /// 批计划每重建一次加一。
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// 由近到远的可见槽位（仅含非空区块）。
    pub fn slots(&self) -> impl Iterator<Item = u32> + '_ {
        self.order.slots()
    }
    /// 刷新可见集合与计划。`lap` 在剔除（0）、排序（1）、批计划（2）结束时各调一次。
    pub fn update(
        &mut self,
        table: &ChunkTable,
        view_proj: Mat4,
        eye: Vec3,
        mut lap: impl FnMut(usize),
    ) -> Change {
        let now = (table.layout(), view_proj, eye);
        let culled = self.seen != Some(now);
        if culled {
            let same = self.cull(table, view_proj)
                && self.seen.is_some_and(|(l, _, at)| l == now.0 && at == eye);
            self.seen = Some(now);
            lap(0);
            if !same {
                self.order.sort(table, eye, self.visible.iter().copied());
                self.planned = None;
                lap(1);
            }
        }
        if self.planned == Some(table.version()) {
            return Change::Same;
        }
        if !culled {
            let before = self.visible.len();
            self.empty_visible.retain(|&slot| {
                let c = table.chunk(slot);
                let filled = c.opaque.is_some() || c.translucent.is_some();
                if filled {
                    self.visible.push(slot);
                }
                !filled
            });
            if self.visible.len() != before {
                self.order.sort(table, eye, self.visible.iter().copied());
                lap(1);
            }
        }
        self.planned = Some(table.version());
        self.revision += 1;
        plan_opaque(
            table,
            &self.order,
            Facing::Eye(eye),
            &mut self.scratch,
            &mut self.opaque,
        );
        plan_translucent_pair(table, &self.order, &mut self.translucent, &mut self.frames);
        lap(2);
        Change::Rebuilt
    }
    fn cull(&mut self, table: &ChunkTable, view_proj: Mat4) -> bool {
        let planes = clip_planes(view_proj);
        self.next.clear();
        self.empty_visible.clear();
        for (slot, o) in (0u32..).zip(table.origins()) {
            let origin = Vec3::new(o[0], o[1], o[2]);
            if !planes.iter().all(|p| p.truncate().dot(origin) + p.w >= 0.) {
                continue;
            }
            let c = table.chunk(slot);
            if c.opaque.is_some() || c.translucent.is_some() {
                self.next.push(slot);
            } else {
                self.empty_visible.push(slot);
            }
        }
        std::mem::swap(&mut self.next, &mut self.visible);
        self.next == self.visible
    }
}
