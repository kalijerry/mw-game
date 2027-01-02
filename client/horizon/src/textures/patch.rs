//! 每列 16 字节。贴图第零级是逐方块轮廓，第二级起是保守最高点。
use super::Coord;
use std::sync::Arc;
use wgpu::{Queue, Texture};

pub(super) const SIDE: usize = 512;
pub(super) const MIPS: u32 = SIDE.ilog2() + 1;
type Column = [u32; 4];

impl crate::Inbox {
    /// 逐格细节的采样和绘制共用此条件，切换画质时不再读上个档位留下的窗口。
    pub fn surface_enabled(&self) -> bool {
        let [fine, _, openings] = self.range.unwrap_or([1e8, 1e8, 0.]);
        let [_, texture, trees, _] = self.controls.unwrap_or([0., 0., 1e8, 1.]);
        fine > 0. && (texture > 0. || trees > 0. || openings > 0.)
    }
}

fn level(y: Coord) -> u32 {
    (y.clamp(-32766, 32767) + 32768) as u32
}

/// 以世界格子定位的近中景窗口。可在后台线程滑移、补齐、建最高点索引后整张交换。
#[derive(Clone)]
pub struct SurfacePatch {
    origin: [Coord; 2],
    columns: Arc<Vec<Column>>,
    bounds: Arc<Vec<Vec<Column>>>,
}

impl SurfacePatch {
    /// 窗口边长，方块。
    pub const SIDE: usize = SIDE;

    /// 只复制与上次窗口重叠的列。世界、材质或洞口选项改变时须传空。
    pub fn new(origin: [Coord; 2], previous: Option<&Self>) -> Self {
        let mut columns = vec![[0; 4]; SIDE * SIDE];
        if let Some(old) = previous {
            let dx = origin[0].saturating_sub(old.origin[0]);
            let dz = origin[1].saturating_sub(old.origin[1]);
            if dx.unsigned_abs() < SIDE as u64 && dz.unsigned_abs() < SIDE as u64 {
                let width = SIDE - dx.unsigned_abs() as usize;
                for row in 0..SIDE - dz.unsigned_abs() as usize {
                    let from = (row + dz.max(0) as usize) * SIDE + dx.max(0) as usize;
                    let to = (row + (-dz).max(0) as usize) * SIDE + (-dx).max(0) as usize;
                    columns[to..to + width].copy_from_slice(&old.columns[from..from + width]);
                }
            }
        }
        Self {
            origin,
            columns: Arc::new(columns),
            bounds: Arc::default(),
        }
    }

    fn index(&self, [x, z]: [Coord; 2]) -> Option<usize> {
        let i = usize::try_from(x.checked_sub(self.origin[0])?).ok()?;
        let j = usize::try_from(z.checked_sub(self.origin[1])?).ok()?;
        (i < SIDE && j < SIDE).then(|| j * SIDE + i)
    }

    /// 新窗口里已经有数据的列无需重算。
    pub fn filled(&self, at: [Coord; 2]) -> bool {
        self.index(at).is_some_and(|i| self.columns[i][0] != 0)
    }

    /// 地表顶面高度，顶面和侧面贴图，洞口距顶面深度和高度。水面继续用高度场。
    pub fn ground(
        &mut self,
        at: [Coord; 2],
        top: Option<Coord>,
        layers: [u8; 2],
        opening: [u8; 2],
    ) {
        let Some(i) = self.index(at) else { return };
        let h = top.map_or(1, level);
        let [up, side] = layers.map(u32::from);
        let [depth, span] = opening.map(u32::from);
        let gap = if depth > 31 {
            0
        } else {
            depth << 21 | span.min(63) << 26
        };
        Arc::make_mut(&mut self.columns)[i] = [h | up << 16 | side << 24, 0, 0, gap];
    }

    /// 叠加一列树干或一片树叶。树叶位图从最高一格往下记，保留针叶间隙。
    pub fn tree(&mut self, at: [Coord; 2], bottom: Coord, top: Coord, leaves: Option<[u8; 3]>) {
        let Some(i) = self.index(at) else { return };
        if bottom >= top {
            return;
        }
        let c = &mut Arc::make_mut(&mut self.columns)[i];
        let (lo, hi) = (level(bottom), level(top));
        if let Some(rgb) = leaves {
            let old = c[1] >> 16;
            let high = old.max(hi);
            let low = if old == 0 { lo } else { lo.min(c[1] & 65535) };
            let color = if hi > old {
                crate::tree::color565(rgb)
            } else {
                c[2] & 65535
            };
            let shift = |mask: u32, above: u32| mask.checked_shl(above).unwrap_or(0);
            let mask =
                shift(c[2] >> 16, high - old) | shift((1 << (hi - lo).min(16)) - 1, high - hi);
            c[1] = low | high << 16;
            c[2] = color | mask << 16;
        } else {
            let old = c[3] & 65535;
            let high = old.max(hi);
            let low = if old == 0 {
                lo
            } else {
                lo.min(old - ((c[3] >> 16) & 31))
            };
            c[3] = (c[3] & !0x1fffff) | high | (high - low).min(31) << 16;
        }
    }

    /// 完成写入后调用一次。先按四格聚合，接着每级二分。共享上传快照无需复制列。
    pub fn finish(&mut self) {
        let mut levels = Vec::new();
        let mut src = self.columns.as_slice();
        let mut width = SIDE;
        while width > 1 {
            let step = if width == SIDE { 4 } else { 2 };
            let size = width / step;
            let mut dst = Vec::with_capacity(size * size);
            for z in (0..width).step_by(step) {
                for x in (0..width).step_by(step) {
                    let mut high = 0;
                    for row in z..z + step {
                        for &[r, g, _, a] in &src[row * width + x..row * width + x + step] {
                            high = high.max(r & 65535).max(g >> 16).max(a & 65535);
                        }
                    }
                    dst.push([high, 0, 0, 0]);
                }
            }
            levels.push(dst);
            width = size;
            src = levels.last().unwrap();
        }
        self.bounds = Arc::new(levels);
    }

    pub(super) fn upload(&self, queue: &Queue, texture: &Texture) -> Option<([Coord; 2], f32)> {
        let highest = self.bounds.last()?.first()?[0];
        super::write(queue, texture, 0, SIDE, bytemuck::cast_slice(&self.columns));
        for (i, level) in self.bounds.iter().enumerate() {
            super::write(
                queue,
                texture,
                (i + 2) as u32,
                SIDE >> (i + 2),
                bytemuck::cast_slice(level),
            );
        }
        Some((self.origin, highest as f32 - 32768.))
    }
}
