//! 叠加界面里按坐标索引的状态随活动维度切换：小地图缓存与个人路标各维度一份。
//!
//! 活动维度由宿主持有（`VoxelGame::active_dimension_slug`）。切换时提交旧地图的改动，
//! 取回最近维度的内存缓存，或先显示空白并等后台读入地图。路标仍由路标域管理，
//! 切维度只换视图的当前维度。文件名规则见 `map_store`。

use super::Overlay;

impl Overlay {
    /// 每帧跟随宿主的活动维度，接收后台读完的地图。
    pub(super) fn follow_dimension(&mut self, game: &mw_play::VoxelGame) {
        self.enter_dimension(game.active_dimension_slug());
        let (loaded, errors) = self.map_store.poll(&self.dim, &mut self.cache);
        if loaded {
            self.gfx.get_mut().mark_dirty();
        }
        for error in errors {
            self.say_fail(error);
        }
    }

    /// 切到 `slug` 对应维度的地图与路标；已在该维度则什么都不做。
    pub(super) fn enter_dimension(&mut self, slug: String) {
        if slug == self.dim {
            return;
        }
        for error in self.map_store.switch(&self.dim, &mut self.cache, &slug) {
            self.say_fail(error);
        }
        self.map_feed = Default::default();
        self.map.bottleneck_pin = None;
        self.cave = Default::default();
        self.gfx.get_mut().mark_dirty();
        self.waypoints.enter(&slug);
        self.dim = slug;
    }

    /// 每帧一次：满 30 秒存一次地图，不等落盘。世界不归本端存档时用。
    pub fn save_in_turn(&mut self) -> Vec<String> {
        if self.now - self.saved_at < 30. {
            return Vec::new();
        }
        self.saved_at = self.now;
        self.save(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NETHER: &str = "base-nether";

    #[test]
    fn waypoints_and_map_are_per_dimension_and_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let main = mw_play::main_dimension_slug();
        let mut o = Overlay::new(Some(dir.path().to_owned()));
        let explored = mw_map::Column {
            height: 12,
            color: [1, 2, 3],
            water: 0,
        };
        o.cache.insert(1, 3, explored);
        o.waypoints.add("main-base", [1, 2, 3]).unwrap();
        o.waypoints.set_home([9, 9, 9]).unwrap();

        o.enter_dimension(NETHER.to_string());
        assert_eq!(o.dim, NETHER);
        assert!(o.waypoints.list().is_empty(), "新维度看不到主维度的路标");
        assert_eq!(o.waypoints.home, None);
        assert!(o.cache.is_empty());
        o.waypoints.add("fort", [5, 6, 7]).unwrap();

        o.enter_dimension(main);
        assert_eq!(o.cache.get(1, 3), Some(explored));
        assert_eq!(o.waypoints.home, Some([9, 9, 9]), "回主维度取回主维度的家");
        assert!(o.waypoints.find("main-base").is_some());
        assert!(o.waypoints.find("fort").is_none());

        // 存下来的路标域字节在另一个视图里读回，各维度的路标都在。
        let bytes = o.waypoints.take_save().unwrap();
        let mut fresh = Overlay::new(Some(dir.path().to_owned()));
        fresh.waypoints.load(Some(&bytes)).unwrap();
        fresh.enter_dimension(NETHER.to_string());
        assert!(fresh.waypoints.find("fort").is_some());
        assert!(fresh.waypoints.find("main-base").is_none());
    }
}
