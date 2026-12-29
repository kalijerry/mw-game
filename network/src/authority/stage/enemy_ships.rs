//! 敌舰布景入口：供功能试玩与自动化验收按蓝图投放和清理敌舰，不修改真实地形。

use super::Scene;
use crate::authority::decks::enemy_ships::{self, EnemyShipSpec, EnemyShipView};
use anyhow::Result;
use mw_coord::Coord;

impl Scene<'_> {
    /// 在 `origin`（船体水面中心）投放一艘默认参数的敌舰，返回载具编号。
    pub fn spawn_enemy_ship(
        &mut self,
        origin: [Coord; 3],
        blueprint: &str,
        heading: u8,
        seed: u64,
    ) -> Result<u32> {
        let spec = EnemyShipSpec::new(blueprint, heading, seed);
        self.spawn_enemy_ship_with(origin, spec)
    }

    /// 在 `origin`（船体水面中心）按自定义难度/打法投放一艘敌舰，返回载具编号。
    pub fn spawn_enemy_ship_with(
        &mut self,
        origin: [Coord; 3],
        spec: EnemyShipSpec,
    ) -> Result<u32> {
        self.land()?;
        enemy_ships::spawn_enemy_ship(self.st, origin, spec, None)
    }

    /// 清理水平范围 `lo..=hi`（x、z）内的全部敌舰及其 AI/舰炮状态。
    pub fn scrap_enemy_ships(&mut self, lo: [Coord; 2], hi: [Coord; 2]) -> Result<usize> {
        self.land()?;
        enemy_ships::scrap_in_rect(self.st, lo, hi)
    }

    /// 读取当前维度全部敌舰的状态快照。
    pub fn enemy_ships(&mut self) -> Result<Vec<EnemyShipView>> {
        self.land()?;
        Ok(self.st.enemy_ship_views())
    }
}
