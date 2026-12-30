//! 底座箱子接口：无论是否启用工厂或库网玩法包，普通箱子均可读写并持久保存。

use crate::chests::{Chests, SharedChest};
use crate::game::VoxelGame;
use mw_world::BlockPos;

impl VoxelGame {
    /// 只有放置者可见授权名单。按需借用当前格，窗口展开期间无需逐帧复制。
    pub fn lock_window(&self, pos: BlockPos) -> Option<&crate::LockWindow> {
        self.locks()
            .get([pos.x, pos.y, pos.z])
            .filter(|a| a.owner() == crate::actions::LOCAL_PLAYER)
            .map(AsRef::as_ref)
    }

    pub(crate) fn allowed(&self, pos: BlockPos) -> bool {
        self.locks()
            .allows([pos.x, pos.y, pos.z], crate::actions::LOCAL_PLAYER)
    }

    /// 容器归属与锁。
    pub(crate) fn locks(&self) -> &mw_mod_containers::Locks {
        &self.dim.simulation.state().base.locks
    }

    /// 只读访问底座箱子表。
    pub fn chests(&self) -> &Chests {
        &self.dim.simulation.state().base.chests
    }

    /// 取得指定位置箱子的共享句柄；方块不是箱子或箱子模块停用时返回 `None`。
    pub fn chest_at(&mut self, pos: BlockPos) -> Option<SharedChest> {
        if let Some(life) = &self.remote_life {
            let (at, block, shared) = life.chest.as_ref()?;
            return (*at == pos && self.window_block(pos) == Some(*block)).then(|| shared.clone());
        }
        None
    }

    /// 该位置的方块是否为六向发射器或投掷器（3×3 容器窗口）。
    pub fn is_emitter_at(&self, pos: BlockPos) -> bool {
        use mw_world::BlockRegistry;
        self.window_block(pos)
            .and_then(|id| self.registry().def(id))
            .is_some_and(|d| mw_mod_containers::dispenser::is_emitter(&d.name))
    }

    /// 给指定位置的抽屉柜装一个加深件，成功返回真（由调用方扣手持物品）。
    pub fn install_depth_kit(&mut self, pos: BlockPos) -> bool {
        let Some(shared) = self.chest_at(pos) else {
            return false;
        };
        self.chests()
            .install_depth_kit(self.dim.streamer.world(), pos, &shared)
    }

    /// 收集当前打开及触达范围内未上锁的候选箱子坐标，按距离升序 + 坐标字典序排列，上限 8 个。
    ///
    /// 仅用于无远端会话的本机测试；走本地服务或远程联机时由服务端权威筛选可用箱子。
    pub fn nearby_fill_containers(&self, open: Option<BlockPos>) -> Vec<[mw_world::Coord; 3]> {
        let eye = [
            self.player.body.pos.x,
            self.player.body.pos.y + f64::from(mw_player::PlayerConfig::default().eye_height),
            self.player.body.pos.z,
        ];
        let origin = eye.map(|v| v.floor() as mw_world::Coord);
        let reach = mw_actions::reach::block_reach();
        let mut coords: Vec<[mw_world::Coord; 3]> = Vec::new();
        for pos in open
            .into_iter()
            .chain(self.chests().entries().keys().copied())
        {
            let arr = [pos.x, pos.y, pos.z];
            if self.allowed(pos) && mw_actions::reach::check_reach(eye, arr, reach).is_ok() {
                coords.push(arr);
            }
        }
        mw_items::fill_plan::sort_container_coords(origin, &mut coords);
        coords.truncate(mw_mod_containers::fill_pull::MAX_FILL_CONTAINERS);
        coords
    }
}
