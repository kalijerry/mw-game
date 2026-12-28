//! 选取与参照实现逐项对照：参照每帧从头剔除、用 `batch` 里的比较排序，再生成批计划。
use super::arena::Slice;
use super::batch::{build_batch_plan, sort_opaque, sort_translucent, BatchPlan, DrawEntry};
use super::chunk_table::{ChunkTable, GpuChunk};
use super::facing::FaceGroups;
use super::select::{mesh_box, Change, Selection};
use glam::{Mat4, Vec3};
use mw_scene::voxel::Frustum;
mod unchanged_view_is_reused_and_every_change_is_noticed_ops;

/// 画一次的全部内容：页、索引个数、基顶点、世界原点。槽位号可以不同，画面由这些决定。
type Drawn = (u32, u32, i32, [f32; 4]);

fn sample(page: u32, n: u32) -> Slice {
    Slice {
        page,
        base_vertex: n * 2,
        vertex_count: 4,
    }
}

struct Rng(u32);

impl Rng {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}

struct Rig {
    table: ChunkTable,
    selection: Selection,
    /// 模拟显存里的原点缓冲：只按报告的区间重写。
    origins: Vec<[f32; 4]>,
    serial: u32,
}

impl Rig {
    fn new() -> Self {
        Self {
            table: ChunkTable::default(),
            selection: Selection::default(),
            origins: Vec::new(),
            serial: 0,
        }
    }

    /// `kind`：0 空区块，1 只有不透明，2 只有半透明，3 两者都有。
    fn put(&mut self, key: [i32; 3], kind: u32, page: u32) {
        self.serial += 1;
        let n = self.serial * 6;
        let chunk = GpuChunk {
            revision: u64::from(n),
            opaque: (kind & 1 != 0).then(|| sample(page, n)),
            faces: FaceGroups::whole(1),
            translucent: (kind & 2 != 0).then(|| sample(page / 2, n)),
            ..Default::default()
        };
        self.table.insert(key, chunk);
    }

    fn update(&mut self, view_proj: Mat4, eye: Vec3) -> Change {
        for r in self.table.take_dirty() {
            let len = self.origins.len().max(r.end);
            self.origins.resize(len, [f32::NAN; 4]);
            self.origins[r.clone()].copy_from_slice(&self.table.origins()[r]);
        }
        self.selection.update(&self.table, view_proj, eye, |_| {})
    }

    fn drawn(&self, plan: &BatchPlan) -> Vec<Drawn> {
        let mut out = Vec::new();
        for run in &plan.runs {
            let start = run.first_cmd as usize;
            assert_eq!(start, out.len(), "区间必须首尾相接");
            for c in &plan.cmds[start..start + run.cmd_count as usize] {
                let origin = self.origins[c.first_instance as usize];
                out.push((run.page, c.index_count, c.base_vertex, origin));
            }
        }
        assert_eq!(out.len(), plan.cmds.len());
        out
    }

    /// 与参照逐条对照，并检查合页结果一致。
    fn check(&self, view_proj: Mat4, eye: Vec3) {
        let frustum = Frustum::from_view_proj(view_proj);
        let (mut opaque, mut translucent, mut visible) = (Vec::new(), Vec::new(), 0);
        for key in self.table.keys() {
            let min = key.map(|v| (v * 16) as f32);
            let (low, high) = mesh_box(min);
            if !frustum.intersects_aabb(low, high) {
                continue;
            }
            visible += 1;
            let centre = Vec3::from(min) + Vec3::splat(8.);
            let chunk = self.table.get(key).expect("表项");
            for (part, list) in [
                (&chunk.opaque, &mut opaque),
                (&chunk.translucent, &mut translucent),
            ] {
                if let Some(p) = part {
                    list.push(DrawEntry {
                        key: *key,
                        page: p.page,
                        dist_sq: centre.distance_squared(eye),
                        first_index: 0,
                        index_count: 6,
                        base_vertex: p.base_vertex,
                        slot: 0,
                    });
                }
            }
        }
        assert_eq!(self.selection.len(), visible);
        sort_opaque(&mut opaque);
        sort_translucent(&mut translucent);
        for (entries, plan) in [
            (opaque, &self.selection.opaque),
            (translucent, &self.selection.translucent),
        ] {
            let mut want = BatchPlan::default();
            build_batch_plan(&entries, &mut want);
            assert_eq!(want.runs, plan.runs);
            let want: Vec<Drawn> = entries
                .iter()
                .map(|e| {
                    let o = e.key.map(|v| (v * 16) as f32);
                    let origin = [o[0], o[1], o[2], 0.];
                    (e.page, e.index_count, e.base_vertex as i32, origin)
                })
                .collect();
            assert_eq!(want, self.drawn(plan));
        }
    }
}

fn camera(eye: Vec3, yaw: f32) -> Mat4 {
    let forward = Vec3::new(yaw.sin(), -0.15, -yaw.cos());
    Mat4::perspective_rh(1.1, 1.6, 0.05, 260.) * Mat4::look_to_rh(eye, forward, Vec3::Y)
}

/// 一片中心对称的区块：相机站在正中时有大量等距的区块，考验次级排序。
fn field(rig: &mut Rig, rng: &mut Rng) {
    for z in -8..8 {
        for y in -2..2 {
            for x in -8..8 {
                rig.put([x, y, z], rng.below(4), rng.below(5));
            }
        }
    }
}

#[test]
fn walking_turning_and_streaming_match_the_reference() {
    let (mut rig, mut rng) = (Rig::new(), Rng(0x9e37_79b9));
    field(&mut rig, &mut rng);
    let (mut eye, mut yaw) = (Vec3::ZERO, 0.);
    for step in 0..400 {
        match rng.below(4) {
            // 走路，跨过区块边界。
            0 => eye += Vec3::new(0.7, 0.1, -1.3),
            1 => yaw += 0.03,
            // 前方加载、后方卸载、原地换网格（透明与不透明随机互换）。
            2 => {
                let ahead = (eye.z / 16.) as i32 - 8;
                for _ in 0..6 {
                    let key = [rng.below(16) as i32 - 8, rng.below(4) as i32 - 2, ahead];
                    rig.put(key, rng.below(4), rng.below(5));
                }
                for _ in 0..5 {
                    let n = rng.below(rig.table.len() as u32) as usize;
                    let key = rig.table.keys()[n];
                    assert!(rig.table.remove(&key).is_some());
                }
            }
            _ => {}
        }
        let vp = camera(eye, yaw);
        rig.update(vp, eye);
        rig.check(vp, eye);
        assert_eq!(rig.update(vp, eye), Change::Same, "第 {step} 步重复");
        rig.check(vp, eye);
    }
}

#[test]
fn plan_translucent_pair_matches_separate_passes() {
    use super::chunk_table::Sheets;
    use super::select::{plan_translucent, plan_translucent_pair, NearFar};
    let mut table = ChunkTable::default();
    let entries = [
        (
            [0, 0, -2],
            0,
            Sheets {
                clear: true,
                wet: false,
                ..Default::default()
            },
        ),
        (
            [1, 0, -2],
            1,
            Sheets {
                clear: false,
                wet: true,
                ..Default::default()
            },
        ),
        (
            [-1, 0, -2],
            0,
            Sheets {
                clear: true,
                ice: true,
                wet: true,
                ..Default::default()
            },
        ),
        (
            [0, 0, -4],
            2,
            Sheets {
                clear: true,
                wet: false,
                ..Default::default()
            },
        ),
        (
            [0, 0, -5],
            2,
            Sheets {
                clear: false,
                wet: true,
                ..Default::default()
            },
        ),
    ];
    for (i, (key, page, sheets)) in entries.into_iter().enumerate() {
        table.insert(
            key,
            GpuChunk {
                revision: i as u64 + 1,
                translucent: Some(sample(page, i as u32 + 1)),
                sheets,
                ..Default::default()
            },
        );
    }
    let mut order = NearFar::default();
    order.sort(&table, Vec3::ZERO, 0..table.len() as u32);
    let (mut t_ref, mut f_ref, mut t_fused, mut f_fused) = Default::default();
    plan_translucent(&table, &order, &mut t_ref, |_| true);
    plan_translucent(&table, &order, &mut f_ref, |s| s.clear);
    plan_translucent_pair(&table, &order, &mut t_fused, &mut f_fused);
    assert_eq!(t_fused, t_ref);
    assert_eq!(f_fused, f_ref);
}

#[test]
fn empty_chunk_replaced_in_place_becomes_visible_without_camera_move() {
    use super::chunk_table::Sheets;
    let mut rig = Rig::new();
    let (eye, vp) = (Vec3::ZERO, camera(Vec3::ZERO, 0.));
    rig.put([0, 0, -2], 0, 0);
    assert_eq!(rig.update(vp, eye), Change::Rebuilt);
    assert_eq!(rig.selection.len(), 1);
    assert!(rig.selection.opaque.cmds.is_empty());
    assert!(rig.selection.translucent.cmds.is_empty());
    assert_eq!(rig.selection.slots().count(), 0);
    rig.table.insert(
        [0, 0, -2],
        GpuChunk {
            revision: 99,
            opaque: Some(sample(1, 10)),
            faces: FaceGroups::whole(1),
            translucent: Some(sample(2, 11)),
            sheets: Sheets {
                clear: true,
                wet: false,
                ..Default::default()
            },
            lamps: Vec::new(),
        },
    );
    assert_eq!(rig.update(vp, eye), Change::Rebuilt);
    assert_eq!(rig.selection.len(), 1);
    assert_eq!(rig.selection.opaque.cmds.len(), 1);
    assert_eq!(rig.selection.translucent.cmds.len(), 1);
    assert_eq!(rig.selection.frames.cmds.len(), 1);
    rig.check(vp, eye);
}
