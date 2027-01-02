//! 后台维护显存槽位的归属。瓦片按世界位置复用，每批只交出变动的像素和对应页表。

use mw_horizon::orbit::{plan_with, Coverage, Node, View};
use mw_world::Coord;
use std::collections::{HashMap, VecDeque};

/// 60×60 图集中的保留上限，包含父层。与全高度着色器的页表容量相同。
pub(super) const LIMIT: usize = 3584;
/// 每帧最多新增约 578 KiB 的颜色和高度。
const BATCH: usize = 128;

/// 完全接管后逐渐减缓缩小速度，让海湾在十万格上空仍占几十个像素。
/// 衔接点两边斜率相同。只改地面取景范围，中心、朝向和世界格坐标都不变。
pub(super) fn projected_height(h: f32) -> f32 {
    let above = (h - 6144.).max(0.);
    h.min(6144.) + 512. * (above / 512.).ln_1p()
}

type Key = ([Coord; 2], u32);

#[derive(Default)]
pub(super) struct Cache {
    pub(super) coverage: Coverage,
    slots: HashMap<Key, u32>,
}

pub(super) struct Pages {
    pub origin: [Coord; 2],
    pub links: Vec<u32>,
    missing: Vec<(usize, u32, Node)>,
    cursor: usize,
}

fn key(n: &Node) -> Key {
    (n.origin, n.level)
}

/// 容纳两个相反朝向的取样。按需分配，像素占用最多约 32 MiB。
/// 每个世界的每个取样线程组各有一份，和显存槽位的淘汰顺序相互独立。
#[derive(Default)]
pub(super) struct Recent {
    order: VecDeque<Key>,
    pixels: HashMap<Key, Vec<[u8; 4]>>,
}

impl Recent {
    pub fn get(&self, n: &Node) -> Option<&[[u8; 4]]> {
        self.pixels.get(&key(n)).map(Vec::as_slice)
    }

    /// 同一批次里每个世界位置只出现一次，只记录没命中的瓦片。
    pub fn remember(&mut self, n: &Node, data: &[[u8; 4]]) {
        if self.order.len() == 2 * LIMIT {
            if let Some(old) = self.order.pop_front() {
                self.pixels.remove(&old);
            }
        }
        self.order.push_back(key(n));
        self.pixels.insert(key(n), data.to_vec());
    }
}

impl Cache {
    /// 不再需要的槽才可分配。只登记已交付的瓦片，中断时可直接按新相机再规划。
    pub fn select(&mut self, view: View) -> Pages {
        // 贴地只看外圈，按需增加望远预算。爬升时平滑放开，俯瞰交接前恢复全部槽位。
        let zoom = (0.54 / (view.fov_y * 0.5).tan()).clamp(1., 3.);
        let base = 768. * zoom;
        let available = base + (LIMIT as f32 - base) * (view.height / 4096.).clamp(0., 1.);
        let nodes = plan_with(view, (available as usize).clamp(16, LIMIT), self.coverage);
        let origin = nodes[0].origin;
        let mut keep = vec![false; LIMIT];
        let mut links = Vec::with_capacity(nodes.len());
        for n in &nodes {
            let mut link = n.first_child << 16;
            if let Some(&slot) = self.slots.get(&key(n)) {
                keep[slot as usize] = true;
                link |= slot + 1;
            }
            links.push(link);
        }
        self.slots.retain(|_, slot| keep[*slot as usize]);
        let mut free = (0..LIMIT).filter(|&i| !keep[i]);
        let mut missing = Vec::new();
        for (index, n) in nodes.into_iter().enumerate() {
            if links[index] & 65535 == 0 {
                missing.push((index, free.next().expect("规划不超过图集容量") as u32, n));
            }
        }
        Pages {
            origin,
            links,
            missing,
            cursor: 0,
        }
    }
}

impl Pages {
    pub fn done(&self) -> bool {
        self.cursor == self.missing.len()
    }

    pub fn batch(&mut self, cache: &mut Cache) -> &[(usize, u32, Node)] {
        let start = self.cursor;
        self.cursor = (start + BATCH).min(self.missing.len());
        let slice = &self.missing[start..self.cursor];
        for &(index, slot, n) in slice {
            cache.slots.insert(key(&n), slot);
            self.links[index] |= slot + 1;
        }
        slice
    }
}

/// 32 列和一圈邻地。相邻瓦片的公共列查询同一个格子，双线性过滤不漏缝。
pub(super) fn sample(n: Node, at: impl Fn(Coord, Coord) -> [u8; 4]) -> Vec<[u8; 4]> {
    let step: Coord = 1 << n.level;
    let point = |axis: usize, i: Coord| n.origin[axis].saturating_add((i - 1) * step + step / 2);
    let mut texels = Vec::with_capacity(34 * 34);
    for row in 0..34 {
        let z = point(1, row);
        for col in 0..34 {
            texels.push(at(point(0, col), z));
        }
    }
    texels
}
