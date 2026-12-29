//! 掉落物集合：生成、推进、合并、拾取。

use crate::bytes::{decode, encode, DecodeError};
use crate::env::DropEnv;
use crate::loc::DropLocation;
use crate::motion_state::{DropMerged, DropMotionState};
use crate::physics::{step_with_env, Field};
use mw_coord::Coord;
use mw_physics::DEFAULT_BASE_GRAVITY;
use std::collections::BTreeMap;

/// 一个掉落物：一堆同种物品。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemDrop {
    /// 本存档内唯一的编号，渲染可用来区分上下浮动的相位。
    pub id: u64,
    /// 位置（格），双精度：离原点再远，落地和拾取也和原点附近一样。
    pub pos: [f64; 3],
    pub vel: [f32; 3],
    /// 物品编号，含义由物品表定义。
    pub item: u32,
    pub count: u32,
    /// 已存在的秒数，满 [`Params::lifetime`] 消失。
    pub age: f32,
    /// 还要多少秒才能被拾取。
    pub delay: f32,
}

/// 可调参数，默认值就是游戏里的手感。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub gravity: f32,
    pub terminal: f32,
    /// 水里上浮的速度。
    pub float_speed: f32,
    pub ground_friction: f32,
    /// 存在多久后消失（秒）。
    pub lifetime: f32,
    /// 玩家身体中心到这个距离内开始被吸过去。
    pub attract_radius: f32,
    pub attract_speed: f32,
    /// 玩家身体中心到这个距离内被拾取。
    pub pickup_radius: f32,
    /// 两个同类掉落物近到这个距离会合并。
    pub merge_radius: f32,
    /// 场上最多的掉落物个数，超过时最老的先消失。
    pub cap: usize,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            gravity: DEFAULT_BASE_GRAVITY as f32,
            terminal: 30.0,
            float_speed: 0.8,
            ground_friction: 8.0,
            lifetime: 300.0,
            attract_radius: 1.8,
            attract_speed: 9.0,
            pickup_radius: 0.5,
            merge_radius: 0.75,
            cap: 512,
        }
    }
}

/// 世界里所有的掉落物。
#[derive(Clone, Debug, Default)]
pub struct Drops {
    pub(crate) list: Vec<ItemDrop>,
    pub(crate) next: u64,
    /// 掉落物编号到不透明数据号。无数据的掉落物不在表里，数据号 0 等同没有。
    pub(crate) data: BTreeMap<u64, u32>,
    /// 掉落物编号到所属维度、附着空间与参考系。普通世界默认位置不在表里，保持 v1/v2 字节兼容。
    pub(crate) locs: BTreeMap<u64, DropLocation>,
    /// 掉落物编号到运行期运动状态（稀疏保存，不落盘，读档默认空表即唤醒态）。
    pub(crate) motion: BTreeMap<u64, DropMotionState>,
    /// 本调度步内待上层消费的合并事件（不落盘）。
    pub(crate) pending_merged: Vec<DropMerged>,
    pub params: Params,
}

impl Drops {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &ItemDrop> {
        self.list.iter()
    }

    /// 在 `pos` 生成一个掉落物，带初速 `vel`，`delay` 秒内不能被拾取。返回它的编号。
    /// `count` 为零时什么也不生成，返回 `None`。不带附加数据。
    pub fn spawn(
        &mut self,
        pos: [f64; 3],
        vel: [f32; 3],
        item: u32,
        count: u32,
        delay: f32,
    ) -> Option<u64> {
        self.spawn_with(pos, vel, item, 0, count, delay)
    }

    /// 在方块中心附近落下一堆物品：按 `max_stack` 拆成几个掉落物，各带一点随机方向的小初速。
    /// 方向由 `id` 决定，同样的调用得到同样的结果，方便回放与测试。
    pub fn scatter(&mut self, pos: [f64; 3], item: u32, count: u32, max_stack: u32, delay: f32) {
        self.scatter_with(pos, item, 0, count, max_stack, delay);
    }

    /// 同 [`Drops::scatter`]，每堆带同一个数据号。
    pub fn scatter_with(
        &mut self,
        pos: [f64; 3],
        item: u32,
        data: u32,
        count: u32,
        max_stack: u32,
        delay: f32,
    ) {
        let max = max_stack.max(1);
        let mut left = count;
        while left > 0 {
            let n = left.min(max);
            left -= n;
            let id = self.next;
            let a = (id as f32) * 2.399_963;
            let v = [a.cos() * 1.2, 3.0, a.sin() * 1.2];
            self.spawn_with(pos, v, item, data, n, delay);
        }
    }

    /// 推进 `dt` 秒：运动、变老、合并、清掉过期的。`max_stack` 给出每种物品一堆最多多少。
    pub fn tick(&mut self, dt: f32, field: &dyn Field, max_stack: &dyn Fn(u32) -> u32) {
        let env = DropEnv::overworld(self.params.gravity, self.params.terminal);
        self.tick_with_env(dt, &env, field, max_stack);
    }

    /// 清除所有掉落物的单调度步脉冲位与最大撞击速率（保留接触、流体、休眠与静止计数）。
    pub fn clear_step_pulses(&mut self) {
        self.motion.retain(|_, s| {
            s.clear_pulses();
            !s.is_default()
        });
    }

    /// 取出并清空本调度步内累积的合并事件。
    pub fn drain_merged(&mut self) -> Vec<DropMerged> {
        std::mem::take(&mut self.pending_merged)
    }

    /// 唤醒指定掉落物（清除 `FLAG_SLEEPING` 并归零静止计数）。
    pub fn wake_drop(&mut self, id: u64) {
        let remove = if let Some(s) = self.motion.get_mut(&id) {
            s.flags &= !crate::motion_state::FLAG_SLEEPING;
            s.rest_steps = 0;
            s.is_default()
        } else {
            false
        };
        if remove {
            self.motion.remove(&id);
        }
    }

    /// 只读查询指定掉落物的运行期运动状态；未记录时返回默认唤醒空态。
    pub fn motion_state(&self, id: u64) -> DropMotionState {
        self.motion.get(&id).copied().unwrap_or_default()
    }

    /// 以显式物理环境推进全部掉落物 `dt` 秒。
    pub fn tick_with_env(
        &mut self,
        dt: f32,
        env: &DropEnv,
        field: &dyn Field,
        max_stack: &dyn Fn(u32) -> u32,
    ) {
        let p = self.params;
        let motion = &mut self.motion;
        for d in &mut self.list {
            d.age += dt;
            d.delay = (d.delay - dt).max(0.0);
            let mut state = motion.get(&d.id).copied().unwrap_or_default();
            step_with_env(d, dt, field, env, p.float_speed, &mut state);
            if state.is_default() {
                motion.remove(&d.id);
            } else {
                motion.insert(d.id, state);
            }
        }
        self.list.retain(|d| d.age < p.lifetime);
        self.merge(max_stack);
        self.prune();
    }

    /// 仅推进指定空间/参考系内的掉落物（使用该空间的地形与参考系环境），不触碰其他空间。
    pub fn tick_in(
        &mut self,
        loc: &DropLocation,
        dt: f32,
        env: &DropEnv,
        field: &dyn Field,
        max_stack: &dyn Fn(u32) -> u32,
    ) {
        self.tick_in_chunks(loc, dt, env, field, max_stack, &|_| true);
    }

    /// 仅推进指定空间且所在区块满足 `active` 的掉落物；范围外保持可见、不老化、不积分也不合并。
    pub fn tick_in_chunks(
        &mut self,
        loc: &DropLocation,
        dt: f32,
        env: &DropEnv,
        field: &dyn Field,
        max_stack: &dyn Fn(u32) -> u32,
        active: &dyn Fn([Coord; 3]) -> bool,
    ) {
        let p = self.params;
        let locs = &self.locs;
        let motion = &mut self.motion;
        let is_target = |d: &ItemDrop| {
            let in_space = match locs.get(&d.id) {
                Some(l) => l.same_space(loc),
                None => loc.is_overworld(),
            };
            in_space && active(d.pos.map(|v| (v.floor() as Coord).div_euclid(16)))
        };
        for d in &mut self.list {
            if is_target(d) {
                d.age += dt;
                d.delay = (d.delay - dt).max(0.0);
                let mut state = motion.get(&d.id).copied().unwrap_or_default();
                step_with_env(d, dt, field, env, p.float_speed, &mut state);
                if state.is_default() {
                    motion.remove(&d.id);
                } else {
                    motion.insert(d.id, state);
                }
            }
        }
        self.list.retain(|d| !is_target(d) || d.age < p.lifetime);
        self.merge_if(max_stack, Some(loc), active);
        self.prune();
    }

    /// 存成字节。
    pub fn to_bytes(&self) -> Vec<u8> {
        encode(&self.list, self.next, &self.data, &self.locs)
    }

    /// 从字节还原，替换现有的掉落物，参数保持不变。
    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), DecodeError> {
        let (list, next, data, locs) = decode(bytes)?;
        self.list = list;
        self.next = next;
        self.data = data;
        self.locs = locs;
        self.motion.clear();
        self.pending_merged.clear();
        Ok(())
    }
}
