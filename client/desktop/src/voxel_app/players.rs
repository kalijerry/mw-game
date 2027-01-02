//! 玩家快照整批替换，短距离按稳定编号插值，撤销或断开当帧消失。
use glam::{DVec3, Quat, Vec3};
use mw_graphics::players::Avatar;
use mw_net::{Aboard, NetSession, PlayerPose, SessionState, VisiblePlayer};
use mw_play::{Footing, VoxelGame};
use mw_player::CellVec;
use mw_player::{Medium, VoxelView};
use mw_scene::voxel::figure::Person;
use mw_world::{BlockPos, BlockRegistry};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
mod visible;

pub(super) mod report;

const LEASE: Duration = Duration::from_millis(3500);
/// 点一下也要让别人看见：挥手状态至少报这么久，够上报一次。
const SWING: Duration = Duration::from_millis(400);

#[derive(Default)]
pub(crate) struct Peers {
    connected: bool,
    visible: BTreeMap<u64, Track>,
    /// 谁主手里拿着什么，物品键带 `base:`。
    held: BTreeMap<u64, String>,
    /// 谁副手里拿着什么。
    off: BTreeMap<u64, String>,
    /// 本机最近一次挥手持续到什么时候。
    swing_until: Option<Instant>,
    /// 谁身上穿着什么盔甲，物品键带 `base:`。
    armor: BTreeMap<u64, [Option<String>; 4]>,
    /// 谁正在挖掘哪个方块及裂纹阶段。
    digs: BTreeMap<u64, mw_net::DigMark>,
    /// 服务端下发的方位指示条开关与隐匿玩家编号。
    locator: mw_net::LocatorState,
    /// 远端玩家造型同步、接收开关与本机屏蔽名单。
    wardrobe: wardrobe::RemoteWardrobe,
}

struct Track {
    name: String,
    previous: PlayerPose,
    current: PlayerPose,
    received: Instant,
    /// 在脚下地面上走多快，格每秒。
    pace: f32,
    footing: Footing,
    /// 上次画是什么时候。
    drawn: Instant,
}

impl Peers {
    pub(super) fn connection(&mut self, state: &SessionState) {
        self.connected = matches!(state, SessionState::Connected { .. });
        if !self.connected {
            self.forget();
        }
    }

    fn clear_visible_state(&mut self) {
        self.visible.clear();
        self.held.clear();
        self.off.clear();
        self.armor.clear();
        self.digs.clear();
        self.locator = mw_net::LocatorState::default();
    }

    fn forget(&mut self) {
        self.clear_visible_state();
        self.wardrobe.reset_session();
    }

    /// 应用服务端发来的造型快照；返回外观或加入代号变化、需清空关节历史的玩家编号。
    pub(super) fn apply_wardrobe(&mut self, snap: mw_net::WardrobeSnapshot) -> Vec<u64> {
        self.wardrobe.apply(snap, &self.visible)
    }

    /// 当前允许渲染的远端造型映射（未启用或被屏蔽的玩家不在其中）。
    pub(super) fn resolved_outfits(&self) -> BTreeMap<u64, mw_net::OutfitRef> {
        self.wardrobe.resolved()
    }

    pub(super) fn share_enabled(&self) -> bool {
        self.wardrobe.share_enabled()
    }

    pub(super) fn set_share_outfit(
        &mut self,
        on: bool,
        game: &VoxelGame,
        local_id: &str,
        session: Option<&NetSession>,
    ) {
        self.wardrobe.set_share_enabled(on);
        let payload = self.wardrobe.share_payload(game.figure_book(), local_id);
        if let Some(session) = session {
            session.set_wardrobe(payload);
        }
    }

    pub(super) fn set_receive_outfits(
        &mut self,
        on: bool,
        session: Option<&NetSession>,
    ) -> Vec<u64> {
        let cleared = self.wardrobe.set_receive_enabled(on);
        if on {
            if let Some(session) = session {
                session.request_wardrobe_snapshot();
            }
        }
        cleared
    }

    pub(super) fn block_outfit_player(&mut self, id: u64) -> bool {
        self.wardrobe.block_player(id)
    }

    pub(super) fn unblock_outfit_player(&mut self, id: u64, session: Option<&NetSession>) -> bool {
        let removed = self.wardrobe.unblock_player(id);
        if removed && self.wardrobe.receive_enabled() {
            if let Some(session) = session {
                session.request_wardrobe_snapshot();
            }
        }
        removed
    }

    /// 服务端发来的方位指示条规则与隐匿名单，整份替换。
    pub(super) fn set_locator(&mut self, state: mw_net::LocatorState) {
        self.locator = state;
    }

    /// 服务端发来的手持名单，整份替换。
    pub(super) fn hold(&mut self, list: mw_net::HeldList) {
        self.held.clear();
        self.off.clear();
        for (id, main, off) in list {
            for (hand, key) in [(&mut self.held, main), (&mut self.off, off)] {
                if !key.is_empty() {
                    hand.insert(id, format!("base:{key}"));
                }
            }
        }
    }

    /// 服务端发来的穿戴名单，整份替换。
    pub(super) fn wear(&mut self, list: mw_net::ArmorList) {
        self.armor = list
            .into_iter()
            .map(|(id, slots)| (id, slots.map(|k| k.map(|s| format!("base:{s}")))))
            .collect();
    }

    /// 宿主按它取第三人称的手持模型。
    pub(super) fn holding(&self) -> &BTreeMap<u64, String> {
        &self.held
    }

    pub(super) fn off_holding(&self) -> &BTreeMap<u64, String> {
        &self.off
    }

    /// 返回其他可见玩家手部杆尖的世界坐标（米），供钓线端点连接使用。
    pub(crate) fn rod_tip_of(&self, id: u64) -> Option<[f64; 3]> {
        let t = self.visible.get(&id)?;
        if t.received.elapsed() >= LEASE {
            return None;
        }
        let f = t.current.feet;
        let (sy, cy) = t.current.yaw.sin_cos();
        let (sp, cp) = t.current.pitch.sin_cos();
        let fwd = [f64::from(sy * cp), f64::from(sp), f64::from(-cy * cp)];
        let right = [f64::from(cy), 0.0, f64::from(sy)];
        Some([
            f[0] + fwd[0] * 0.55 + right[0] * 0.25,
            f[1] + 1.38 + fwd[1] * 0.35,
            f[2] + fwd[2] * 0.55 + right[2] * 0.25,
        ])
    }

    /// 换维度：旧维度里的玩家不再可见，等新维度的可见集合到达。
    pub(super) fn dimension_changed(&mut self) {
        self.clear_visible_state();
        self.wardrobe.clear_peers();
    }

    /// 本机这一帧在挖或打。
    pub(super) fn swing(&mut self) {
        self.swing_until = Some(Instant::now() + SWING);
    }

    /// 这一下挥手是否还没挥完。
    pub(super) fn swinging(&self) -> bool {
        self.swing_until.is_some_and(|until| Instant::now() < until)
    }

    pub(super) fn send(&mut self, game: &VoxelGame, session: Option<&NetSession>) {
        let Some(session) = session else {
            return;
        };
        if !self.connected || !game.remote_ready() {
            self.forget();
            session.set_pose(None);
            return;
        }
        session.set_pose(Some(report::pose(game, self.swinging())));
    }

    #[cfg(test)]
    pub(super) fn apply(
        &mut self,
        game: &VoxelGame,
        players: Vec<VisiblePlayer>,
        received: Instant,
    ) {
        let _ = self.apply_and_prune(game, players, received);
    }

    pub(super) fn apply_and_prune(
        &mut self,
        game: &VoxelGame,
        players: Vec<VisiblePlayer>,
        received: Instant,
    ) -> Vec<u64> {
        if self.connected && received.elapsed() < LEASE {
            self.replace(game, players, received);
            return self.wardrobe.retain_visible(&self.visible);
        }
        Vec::new()
    }

    fn replace(&mut self, game: &VoxelGame, players: Vec<VisiblePlayer>, received: Instant) {
        let old = std::mem::take(&mut self.visible);
        for p in players {
            let mut t = Track {
                name: p.name,
                previous: p.pose,
                current: p.pose,
                received,
                pace: 0.,
                footing: Footing::default(),
                drawn: received,
            };
            if let Some(prev) = old.get(&p.id) {
                (t.footing, t.drawn) = (prev.footing, prev.drawn);
                let step = Step::between(game, &prev.current, &p.pose);
                let delta = (step.to - step.from).as_vec3();
                let apart = received.saturating_duration_since(prev.received);
                if delta.length() < 3. && apart < Duration::from_millis(400) {
                    t.previous = prev.current;
                    // 步子按格子坐标里走了多远算，环或车带着人走不迈腿。
                    t.pace = (delta.x.hypot(delta.z) / apart.as_secs_f32().max(0.04)).min(8.);
                }
            }
            self.visible.insert(p.id, t);
        }
    }
}

/// 一名玩家两次快照之间怎么走。站在同一个会动的结构上时用格子坐标，跟着画面里的环或车走，
/// 不然结构一快人就滑到外面。
struct Step {
    deck: Option<u32>,
    from: DVec3,
    to: DVec3,
    yaw: [f32; 2],
    pitch: [f32; 2],
}

struct Occlusion<'a>(&'a VoxelGame);

#[cfg(all(test, feature = "factory"))]
mod deck_live;
mod dig;
pub(crate) use dig::draw_cracks;
mod marks;
#[cfg(test)]
mod tests;
mod wardrobe;
#[cfg(test)]
mod wardrobe_live;
