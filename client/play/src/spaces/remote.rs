//! 联机时的附着空间：环的方块和转动由服务端给出，这里照服务端的游戏时间摆放。
//!
//! 环上还不能挖放。成形的熔星炉也在清单里，两道斜环照它们画。
use super::{Rider, SpaceHost, Stash};
use crate::game::VoxelGame;
use glam::{DQuat, DVec3, Vec3};
use mw_forge_ring::{decode_owner, wrap, Facing};
use mw_motion::Time;
use mw_player::{Carried, Look};
use mw_space::Placed;
use mw_space_store::{Space, SpaceKey};
use mw_space_walk::decode_ring;
use mw_stream::SlotMap;
use mw_world::{BlockPos, Registry, AIR};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

/// 差得比这多就直接跳到新的时间，毫秒。
const JUMP_MS: f64 = 1000.0;
/// 每次校对改掉多少误差。网络有快有慢，不全信一次的结果。
const TRUST: f64 = 0.5;
/// 误差在这么长时间里慢慢改完，毫秒。改完之前时间一直往前走，环不会倒转。
const SPREAD_MS: f64 = 1000.0;

/// 服务端的游戏时间，两次校对之间按本机时钟往下算。
#[derive(Default)]
pub(super) struct Clock(Option<Anchor>);

#[derive(Clone, Copy)]
struct Anchor {
    at: Instant,
    ms: f64,
    /// 还要慢慢补上的误差，毫秒。
    fix: f64,
}

impl Clock {
    fn sync(&mut self, server_ms: u64, received: Instant) {
        let told = server_ms as f64;
        let (ms, fix) = match self.0.map(|a| a.show(received)) {
            Some(shown) if (told - shown).abs() < JUMP_MS => (shown, (told - shown) * TRUST),
            _ => (told, 0.0),
        };
        self.0 = Some(Anchor {
            at: received,
            ms,
            fix,
        });
    }

    fn show(&self, now: Instant) -> u64 {
        self.0.map_or(0, |a| a.show(now) as u64)
    }
}

impl Anchor {
    fn show(&self, now: Instant) -> f64 {
        let gone = now.saturating_duration_since(self.at).as_secs_f64() * 1000.0;
        self.ms + gone + self.fix * (gone / SPREAD_MS).min(1.0)
    }
}

/// 服务端说有的东西。
#[derive(Default)]
pub(super) struct Told {
    pub clock: Clock,
    pub forges: Vec<(BlockPos, Facing)>,
}

/// 服务端发来的附近大环清单。
#[derive(Clone, Debug)]
pub struct RemoteDecks {
    /// 服务端当时的游戏时间，毫秒。
    pub now_ms: u64,
    /// 清单到达的时刻。
    pub received: Instant,
    /// 每座环的编号，以及摆放、转动和所属熔星炉的文本。
    pub rings: Vec<(u32, Vec<u8>)>,
    /// 成形熔星炉的控制器，和朝向在 `Facing::ALL` 里的序号。
    pub forges: Vec<([i32; 3], u8)>,
}

impl SpaceHost {
    /// 远程局的空表，内容等服务端发来。
    pub(crate) fn remote(registry: &Arc<Registry>, slots: SlotMap) -> Self {
        Self {
            registry: Some(registry.clone()),
            painter: super::draw::Painter::new(slots),
            told: Some(Told::default()),
            ..Self::default()
        }
    }

    /// 放进一座环的方块。已经有的只改不同的格子，画面照常只补改过的地方。
    fn fill(&mut self, key: SpaceKey, bytes: &[u8]) -> Result<(), String> {
        let registry = self.registry.clone().ok_or("没有方块表")?;
        let wrap = wrap().ok_or("大环的尺寸不能首尾相接")?;
        let (mut next, missing) =
            Space::unpack(bytes, Some(wrap), &*registry).map_err(|e| e.to_string())?;
        if !missing.is_empty() {
            eprintln!("环上有不认识的方块，按空气显示：{}", missing.join("、"));
        }
        let Some(old) = self.spaces.get_mut(key) else {
            next.take_changes();
            self.spaces.put(key, next);
            return Ok(());
        };
        for (at, _) in old.cells() {
            if next.get(at) == AIR {
                old.set(at, AIR);
            }
        }
        for (at, block) in next.cells() {
            if old.get(at) != block {
                old.set(at, block);
            }
        }
        Ok(())
    }

    /// 照清单增减环。没收到方块的先不放。
    fn list(&mut self, decks: &RemoteDecks) -> Result<(), String> {
        let Some(told) = &mut self.told else {
            return Err("不是远程局".into());
        };
        told.clock.sync(decks.now_ms, decks.received);
        told.forges = (decks.forges.iter())
            .filter_map(|&([x, y, z], facing)| {
                let facing = *Facing::ALL.get(usize::from(facing))?;
                Some((BlockPos::new(x, y, z), facing))
            })
            .collect();
        let listed: BTreeSet<SpaceKey> = decks.rings.iter().map(|r| SpaceKey(r.0)).collect();
        let held: Vec<SpaceKey> = self.spaces.iter().map(|(key, _)| key).collect();
        for key in held.into_iter().filter(|key| !listed.contains(key)) {
            self.remove_ring(key);
        }
        for (key, note) in &decks.rings {
            let key = SpaceKey(*key);
            if self.spaces.get(key).is_none() {
                continue;
            }
            let (ring, _) = decode_ring(note).ok_or("服务端发来的环读不出")?;
            if self.rings.get(&key) != Some(&ring) {
                self.attach(key, ring)?;
            }
            match decode_owner(note) {
                Some(owner) => self.owners.insert(key, owner),
                None => self.owners.remove(&key),
            };
        }
        Ok(())
    }

    fn placed(&self, key: SpaceKey) -> Option<Placed> {
        let now = Time::from_ms(i64::try_from(self.now_ms).ok()?);
        self.rings.get(&key)?.placed(now)
    }
}

impl VoxelGame {
    /// 收到一座环的全部方块，见 `mw_space_store::Space::pack`。
    pub fn apply_remote_deck_blocks(&mut self, space: u32, blocks: &[u8]) -> Result<(), String> {
        if self.dim.spaces.told.is_none() {
            return Err("不是远程局".into());
        }
        self.dim.spaces.fill(SpaceKey(space), blocks)
    }

    /// 收到附近大环的清单，每次都是完整的一份。
    pub fn apply_remote_decks(&mut self, decks: &RemoteDecks) -> Result<(), String> {
        self.dim.spaces.list(decks)
    }

    /// 换维度：旧维度的环全部撤下。
    pub(crate) fn forget_remote_decks(&mut self) {
        let host = &mut self.dim.spaces;
        let gone = host.withdraw();
        self.dims.travel.stale_spaces.extend(gone);
        if let (Some(registry), Some(slots)) = (host.registry.clone(), host.painter.slots()) {
            *host = SpaceHost::remote(&registry, slots.clone());
        }
    }

    /// 联机时环转到哪一刻，毫秒：服务端的游戏时间。
    pub(crate) fn remote_space_ms(&self) -> u64 {
        let told = self.dim.spaces.told.as_ref();
        told.map_or(0, |t| t.clock.show(Instant::now()))
    }

    /// 玩家站在哪座环上，以及格子坐标里的脚底、偏航和俯仰，上报给服务端用。
    pub fn aboard(&self) -> Option<(u32, Vec3, f32, f32)> {
        let host = &self.dim.spaces;
        let (key, inner) = (host.rider.current()?, host.stash?.inner);
        Some((key.0, inner.pos, inner.look.yaw, inner.look.pitch))
    }

    /// 照服务端的说法把玩家放到一座环的格子坐标上。没有这座环时返回假，什么也不做。
    pub fn put_aboard(&mut self, space: u32, feet: Vec3, yaw: f32, pitch: f32) -> bool {
        let host = &mut self.dim.spaces;
        let key = SpaceKey(space);
        let Some(placed) = host.placed(key) else {
            return false;
        };
        // 本来就在这座环上时，视角以本机为准，免得每次纠正都往回甩。
        let own = host.stash.filter(|_| host.rider.current() == Some(key));
        let look = own.map_or(Look { yaw, pitch }, |s| s.inner.look);
        host.rider = Rider::inside(key, placed);
        host.stash = Some(Stash {
            inner: Carried {
                pos: feet,
                previous: feet,
                vel: Vec3::ZERO,
                look,
            },
            shown: None,
        });
        true
    }

    /// 环上一点此刻在主世界的位置，以及那里的上下左右怎么转。没有这座环时为 `None`。
    pub fn deck_spot(&self, space: u32, at: Vec3) -> Option<(Vec3, glam::Quat)> {
        let placed = self.dim.spaces.placed(SpaceKey(space))?;
        let at = at.as_dvec3().to_array();
        let turn = DQuat::from_array(placed.turn_at(at).0);
        Some((
            DVec3::from(placed.point_out(at)).as_vec3(),
            turn.normalize().as_quat(),
        ))
    }

    /// 环上两点之间沿格子最近的走法：`to` 换成离 `from` 不超过半圈的写法。
    pub fn deck_near(&self, from: Vec3, to: Vec3) -> Vec3 {
        let grid = mw_space::Grid::Ring(mw_ring::RingShape::standard());
        let near = grid.near(to.as_dvec3().to_array(), from.as_dvec3().to_array());
        DVec3::from(near).as_vec3()
    }
}

#[cfg(test)]
mod tests;
