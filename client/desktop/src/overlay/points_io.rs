//! 路标的读取与提交。单机只有一名玩家（记为 1）。路标与个人家都由服务端下发（见 `adopt_points`），
//! 本机不读写存档里的路标域，所以开局时路标为空，也不单独落盘。

use super::Overlay;

/// 单机唯一玩家在路标域里的编号。
pub(super) const SOLO: u64 = 1;

impl Overlay {
    /// 开局时路标为空：远程局没有本地存档可读，路标和个人家等服务端下发。
    pub(super) fn load_points(&mut self) -> Result<(), String> {
        self.waypoints.load(None)?;
        #[cfg(feature = "claims")]
        self.waypoints.set_main_home(None);
        Ok(())
    }

    /// 联机和新版单机：换入服务端发来的本人路标，地图和小地图跟着变。
    pub fn adopt_points(&mut self, book: &[u8]) {
        if let Err(e) = self.waypoints.adopt_remote(book) {
            eprintln!("waypoints from server: {e}");
        }
    }
}
