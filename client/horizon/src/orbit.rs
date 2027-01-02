//! 以屏幕上地表列的大小为目标，从粗到细分配全高度地表瓦片。
//!
//! 对齐世界原点。每张瓦片每边固定 32 列，细分时保留父层，后台可以先交付
//! 计划的前缀。每次只拆一张瓦片，先满足投影面积较大的可见区域。

use glam::DVec3;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

// 与宿主传入的世界格坐标同宽，不引入世界库。
type Coord = i64;
const ROOT_LEVEL: u32 = 20;
const ROOT_WIDTH: Coord = 32 << ROOT_LEVEL;
const ROOTS: usize = 16;

/// 相机和本轮地表细分目标，朝向采用世界坐标轴。
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// 相机正下方的世界格坐标，按 x、z 排列。
    pub center: [Coord; 2],
    /// 相机高出海面的格数。
    pub height: f32,
    /// 相机向前方向，按 x、y、z 排列。
    pub forward: [f32; 3],
    /// 画面的宽和高，单位为像素。
    pub size: [u32; 2],
    /// 垂直视野，单位为弧度。
    pub fov_y: f32,
    /// 地表一列的目标屏幕宽度，单位为像素。
    pub pixels: f32,
}

/// 一张按世界格对齐的正方形瓦片。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Node {
    /// 瓦片的最小 x、z 格坐标。
    pub origin: [Coord; 2],
    /// 每列边长为 2 的 level 次方格。
    pub level: u32,
    /// 0 表示叶子，否则指向四个连续孩子，排列顺序为 x + 2 * z。
    pub first_child: u32,
}

/// 返回至多 `limit` 张瓦片，父节点总在孩子之前。
///
/// 前 16 张是 4×4 的根层，x 变化最快，中心取最接近相机的根层格点。
/// 不足 16 张返回空表。只消费前缀时，不在前缀内的子节点用其父节点代替。
pub fn plan(view: View, limit: usize) -> Vec<Node> {
    plan_with(view, limit, Coverage::default())
}

/// 对快速移动的额外限制。视野外的余量只改变取样范围，不改变屏幕像素大小。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coverage {
    /// 视锥半宽和半高的倍率，1 表示只保留画面内的精细层。
    pub overscan: f32,
    /// 飞行时停在两格步长，不能向后台提交逐格取样。
    pub fast: bool,
}

impl Default for Coverage {
    fn default() -> Self {
        Self {
            overscan: 1.04,
            fast: false,
        }
    }
}

/// 按当前视锥和飞行状态规划。节点按后台取样优先级排列，允许中断和续传。
pub fn plan_with(view: View, limit: usize, coverage: Coverage) -> Vec<Node> {
    if limit < ROOTS {
        return Vec::new();
    }
    let mut nodes = Vec::with_capacity(limit.min(4096));
    let anchor = view.center.map(|v| {
        let nearest = v.saturating_add(ROOT_WIDTH / 2).div_euclid(ROOT_WIDTH);
        let first = (nearest - 2).clamp(Coord::MIN / ROOT_WIDTH, Coord::MAX / ROOT_WIDTH - 4);
        first * ROOT_WIDTH
    });
    for i in 0..ROOTS {
        nodes.push(Node {
            origin: [
                anchor[0] + (i % 4) as Coord * ROOT_WIDTH,
                anchor[1] + (i / 4) as Coord * ROOT_WIDTH,
            ],
            level: ROOT_LEVEL,
            first_child: 0,
        });
    }
    let Some(camera) = Camera::new(view, coverage) else {
        return nodes;
    };
    // 正浮点数的位序与数值序一致。同分时优先拆分先到的父节点。
    let mut queue = BinaryHeap::new();
    let mut pushed = 0;
    while nodes.len() <= limit.min(u32::MAX as usize) - 4 {
        for (index, node) in nodes.iter().enumerate().skip(pushed) {
            if let Some(score) = camera.score(*node) {
                queue.push((score.to_bits(), Reverse(index)));
            }
        }
        pushed = nodes.len();
        let Some((_, Reverse(index))) = queue.pop() else {
            break;
        };
        nodes[index].first_child = pushed as u32;
        let parent = nodes[index];
        let level = parent.level - 1;
        let width = 32 << level;
        for i in 0..4 {
            nodes.push(Node {
                origin: [
                    parent.origin[0] + (i % 2) * width,
                    parent.origin[1] + (i / 2) * width,
                ],
                level,
                first_child: 0,
            });
        }
    }
    nodes
}

struct Camera {
    center: [Coord; 2],
    height: f64,
    focal: f64,
    planes: [DVec3; 4],
    focus: [DVec3; 4],
    zoom: f64,
    ground: f64,
    fast: bool,
}

impl Camera {
    fn new(view: View, coverage: Coverage) -> Option<Self> {
        let [w, h] = view.size.map(f64::from);
        let y = (f64::from(view.fov_y) * 0.5).tan();
        if w == 0. || h == 0. || !view.height.is_finite() || !y.is_finite() || y <= 0. {
            return None;
        }
        let forward = DVec3::from_array(view.forward.map(f64::from)).try_normalize()?;
        let right = forward.cross(DVec3::Y).try_normalize().unwrap_or(DVec3::X);
        let up = right.cross(forward);
        let frustum = |scale: f64| {
            let vertical = forward * (y * scale);
            let horizontal = vertical * (w / h);
            [
                horizontal - right,
                horizontal + right,
                vertical - up,
                vertical + up,
            ]
        };
        let height = f64::from(view.height).max(1.);
        // 常规视野半角正切最小约 0.54。缩窄后在像素投影之外，额外优先细化画面中央。
        let zoom = (0.54 / y).clamp(1., 3.);
        Some(Self {
            center: view.center,
            height,
            focal: h / (2. * y * f64::from(view.pixels).max(0.5)),
            planes: frustum(f64::from(coverage.overscan.max(1.))),
            focus: frustum(0.38),
            zoom,
            ground: (1. - height / 4096.).max(0.),
            fast: coverage.fast,
        })
    }

    fn score(&self, node: Node) -> Option<f64> {
        if node.level <= u32::from(self.fast) {
            return None;
        }
        let step = f64::from(1_u32 << node.level);
        let half = 16. * step;
        let delta = DVec3::new(
            (node.origin[0] - self.center[0]) as f64 + half,
            -self.height,
            (node.origin[1] - self.center[1]) as f64 + half,
        );
        // 贴地时中心已有细场。不要在不可见的脚下耗尽预算，也给越过海平面的山脊留余地。
        let x = (delta.x.abs() - half).max(0.);
        let z = (delta.z.abs() - half).max(0.);
        let near = self.ground * 1024.;
        if delta.x.abs().max(delta.z.abs()) + half < near {
            return None;
        }
        let distance = (x * x + z * z + self.height * self.height).sqrt().max(near);
        // 低空外圈到 65536 格为止，高度接近俯瞰交接线时逐渐放开远端。
        if distance * self.ground > 65536. {
            return None;
        }
        let visible = |planes: &[DVec3; 4]| {
            planes.iter().all(|p| {
                p.dot(delta) + half * (p.x.abs() + p.z.abs()) + self.ground * 192. * p.y.abs() >= 0.
            })
        };
        let weight = if !visible(&self.planes) {
            // 使用常规焦距的八分之一准备转身，望远时不加密背面。
            0.125 / self.zoom
        } else if self.zoom > 1. && visible(&self.focus) {
            self.zoom
        } else {
            1.
        };
        let width = step * self.focal / distance * weight;
        // 俯瞰用投影面积排队。贴地看山体仍有侧面的投影，不能因俯角趋零而饥饿。
        let aspect = (self.height / distance).max(self.ground * 0.35);
        (width > 1.).then_some(width * width * aspect)
    }
}
