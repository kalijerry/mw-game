//! 建造效率辅助：实时朝向虚影预览、水平镜像对称轴与范围填充/替换预览状态。
//!
//! 朝向虚影复用 `placement_ctx`、`registry.placement`、`stack_slab` 与 `can_stand` 同一规则源；
//! 镜像映射复用 `mw_sculpt::mirror_region`，确保客户端预览与权威服务端实际落块零偏差。

use crate::doors::DoorIds;
use crate::game::VoxelGame;
use mw_player::{Camera, CellVec, Hit};
use mw_sculpt::{mirror_region, MirrorAxis, Region};
use mw_world::{
    can_stand, delta3, fluid::replaceable, BlockId, BlockPos, BlockRegistry, Coord, Face,
    Placement, Shape, StateKind,
};

/// 实时放置虚影的预演信息，供桌面端双后端绘制轮廓与正面指示箭头。
#[derive(Clone, Debug, PartialEq)]
pub struct GhostPreview {
    /// 预计落格的世界坐标（64 位 `Coord`）。
    pub cell: [Coord; 3],
    /// 按当前视角与点击面解析后的目标方块编号。
    pub block: BlockId,
    /// 目标方块稳定名称。
    pub block_name: String,
    /// 方块状态族（若属于状态族）。
    pub state_kind: Option<StateKind>,
    /// 状态族内变体序号。
    pub state_index: u8,
    /// 正面/朝向/轴向指示向量（单位整数方向）。
    pub facing: Option<[i32; 3]>,
    /// 落格内局部包围盒列表（相对 `cell`，0.0..=1.0 或双格门 0.0..=2.0）。
    pub boxes: Vec<([f32; 3], [f32; 3])>,
    /// 当前是否满足支撑与站立放置条件。
    pub valid: bool,
    /// 是否正在与既有半砖合并为整格。
    pub stacked_slab: bool,
}

/// 范围建构预览类型（仅创造或授权建筑师可见）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RangePreview {
    /// 范围填充预览。
    Fill { pattern: String },
    /// 范围替换预览。
    Replace { from: Option<String>, to: String },
}

/// 水平镜像预览返回值：`(对称轴, 源选区最小/最大角, 镜像选区最小/最大角)`。
pub type MirrorOutline = (
    MirrorAxis,
    ([Coord; 3], [Coord; 3]),
    ([Coord; 3], [Coord; 3]),
);

/// 客户端镜像对称线与范围建构预览状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildAssist {
    /// 当前启用的水平镜像对称平面；`None` 表示关闭。
    pub mirror: Option<MirrorAxis>,
    /// 当前武装的范围填充/替换预览模式。
    pub range_preview: Option<RangePreview>,
}

/// 按状态族与方块名称推导正面/朝向/轴向指示向量。
fn facing_of(name: &str, kind: Option<StateKind>, idx: u8, ctx: &Placement) -> Option<[i32; 3]> {
    let h_dir = |i: u8| match i % 4 {
        0 => [0, 0, -1],
        1 => [1, 0, 0],
        2 => [0, 0, 1],
        _ => [-1, 0, 0],
    };
    let face_dir = |f: Face| f.axes().0;
    match kind {
        Some(StateKind::Facing4) => Some(h_dir(idx)),
        Some(StateKind::Facing6) => Some(match idx {
            0..=3 => h_dir(idx),
            4 => [0, 1, 0],
            _ => [0, -1, 0],
        }),
        Some(StateKind::Axis) => Some(match idx {
            1 => [1, 0, 0],
            2 => [0, 0, 1],
            _ => [0, 1, 0],
        }),
        Some(StateKind::Slab) => Some(if idx == 1 { [0, 1, 0] } else { [0, -1, 0] }),
        Some(StateKind::Stairs) => Some(h_dir(idx % 4)),
        Some(StateKind::Mounted) => Some(match idx {
            0..=3 => h_dir(idx),
            _ => [0, -1, 0],
        }),
        Some(StateKind::Hanging) => Some(if idx == 1 { [0, 1, 0] } else { [0, -1, 0] }),
        None if is_door_or_special_facing(name) => Some(face_dir(ctx.horizontal.opposite())),
        None => None,
    }
}

fn is_door_or_special_facing(name: &str) -> bool {
    let short = name.strip_prefix("base:").unwrap_or(name);
    [
        "door",
        "hatch",
        "trapdoor",
        "piston",
        "observer",
        "dispenser",
        "dropper",
        "hopper",
        "shelf",
        "sign",
    ]
    .iter()
    .any(|kw| short.contains(kw))
}

fn boxes_for(reg: &dyn BlockRegistry, block: BlockId, name: &str) -> Vec<([f32; 3], [f32; 3])> {
    if name.contains("door_wood") || DoorIds::lookup(reg).is_some_and(|d| d.is_door(block)) {
        return vec![([0.0, 0.0, 0.0], [1.0, 2.0, 1.0])];
    }
    match reg.def(block).map(|d| &d.shape) {
        Some(Shape::Boxes(list)) => list.iter().map(|b| b.to_f32()).collect(),
        Some(Shape::Cross(b)) => vec![b.to_f32()],
        Some(Shape::Parts(p)) => p.core_aabbs().iter().map(|b| b.to_f32()).collect(),
        Some(Shape::Full) | None => vec![([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])],
    }
}

impl VoxelGame {
    /// 计算当前准星与手持方块对应的朝向虚影预览；非朝向/非状态方块返回 `None`。
    pub fn ghost_preview(
        &self,
        hit: Option<Hit>,
        cam: &Camera,
        held: Option<BlockId>,
    ) -> Option<GhostPreview> {
        let (hit, held) = (hit?, held?);
        if hit.normal == CellVec::ZERO {
            return None;
        }
        let ctx = self.placement_ctx(hit, cam);
        let stacked = self.stack_slab(Some(hit), held);
        let (at, resolved, stacked_slab) = match stacked {
            Some((pos, full)) => (pos, full, true),
            None => {
                let target = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
                let replace = self.block(target).is_some_and(|id| {
                    replaceable(&*self.registry, id)
                        || self.registry.def(id).is_some_and(|d| d.replace_on_place())
                });
                let pos = if replace {
                    target
                } else {
                    target.offset(delta3(hit.normal.to_array(), [0; 3]))
                };
                (pos, self.registry.placement(held, &ctx), false)
            }
        };
        let state = self.registry.state(resolved);
        let block_name = self
            .registry
            .def(resolved)
            .map(|d| d.name.clone())
            .unwrap_or_default();
        if state.is_none() && !is_door_or_special_facing(&block_name) {
            return None;
        }
        let valid =
            stacked_slab || can_stand(self.dim.streamer.world(), &*self.registry, at, resolved);
        let facing = facing_of(
            &block_name,
            state.map(|s| s.kind),
            state.map_or(0, |s| s.index),
            &ctx,
        );
        Some(GhostPreview {
            cell: [at.x, at.y, at.z],
            block: resolved,
            boxes: boxes_for(&*self.registry, resolved, &block_name),
            block_name,
            state_kind: state.map(|s| s.kind),
            state_index: state.map_or(0, |s| s.index),
            facing,
            valid,
            stacked_slab,
        })
    }

    /// 只读访问建造辅助状态（镜像平面与范围预览）。
    pub fn build_assist(&self) -> &BuildAssist {
        &self.build_assist
    }

    /// 设置水平镜像对称平面；仅创造或授权建筑师允许启用。
    pub fn set_mirror_axis(&mut self, axis: Option<MirrorAxis>) -> Result<(), &'static str> {
        if axis.is_some() && !self.sculpt_allowed {
            return Err("build_qol.mirror.denied");
        }
        self.build_assist.mirror = axis;
        Ok(())
    }

    /// 设置范围建构预览模式；仅创造或授权建筑师允许启用。
    pub fn set_range_preview(&mut self, mode: Option<RangePreview>) -> Result<(), &'static str> {
        if mode.is_some() && !self.sculpt_allowed {
            return Err("build_qol.mirror.denied");
        }
        self.build_assist.range_preview = mode;
        Ok(())
    }

    /// 若当前已授权且同时设置了水平镜像平面与雕刻选区，返回 `(对称轴, 源框, 镜像框)`。
    pub fn mirror_preview_outline(&self) -> Option<MirrorOutline> {
        if !self.sculpt_allowed {
            return None;
        }
        let axis = self.build_assist.mirror?;
        let (min, max) = self.sculpt_outline()?;
        let r = Region::from_corners(
            BlockPos::new(min[0], min[1], min[2]),
            BlockPos::new(max[0], max[1], max[2]),
        );
        let mr = mirror_region(r, axis).ok()?;
        Some((
            axis,
            ([r.min.x, r.min.y, r.min.z], [r.max.x, r.max.y, r.max.z]),
            (
                [mr.min.x, mr.min.y, mr.min.z],
                [mr.max.x, mr.max.y, mr.max.z],
            ),
        ))
    }

    /// 根据当前镜像平面与模式生成权威 `//sculpt` 命令行；未授权或缺少选区时返回 `Err`。
    pub fn range_commit_command(&self) -> Result<String, &'static str> {
        if !self.sculpt_allowed {
            return Err("build_qol.mirror.denied");
        }
        let Some(mode) = &self.build_assist.range_preview else {
            return Err("play.sculpt.invalid");
        };
        let Some(axis) = self.build_assist.mirror else {
            return Ok(match mode {
                RangePreview::Fill { pattern } => format!("//set {pattern}"),
                RangePreview::Replace {
                    from: Some(from),
                    to,
                } => format!("//replace {from} {to}"),
                RangePreview::Replace { from: None, to } => format!("//replace {to}"),
            });
        };
        Ok(match mode {
            RangePreview::Fill { pattern } => {
                format!("//mset {pattern} {} {}", axis.label(), axis.coord())
            }
            RangePreview::Replace {
                from: Some(from),
                to,
            } => format!("//mreplace {from} {to} {} {}", axis.label(), axis.coord()),
            RangePreview::Replace { from: None, to } => {
                format!("//mreplace {to} {} {}", axis.label(), axis.coord())
            }
        })
    }
}
