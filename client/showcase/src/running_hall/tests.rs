//! 样板厂房逐座试搭。

use super::*;
use mw_network::authority::Scene;

/// 服务端一拍的游戏毫秒数。
const BEAT_MS: u64 = 50;

impl Sample {
    /// 读档后补料、清空成品柜，再走一遍开工时长，返回新出的件数。
    fn again(&self, scene: &mut Scene<'_>) -> anyhow::Result<u32> {
        let spot = |cell| {
            let at = self.at(cell);
            [at.x, at.y, at.z]
        };
        scene.load(spot([0, 0, 0]), spot(self.print().last))?;
        for &(at, _) in self.parts {
            scene.load(spot(at), spot(at))?;
        }
        for &(at, key, n) in self.goods {
            let gap = n.saturating_sub(scene.count(spot(at), key)?);
            if gap > 0 {
                scene.stock(spot(at), key, gap)?;
            }
        }
        for &(at, key, ml) in self.fluids {
            let gap = ml.saturating_sub(scene.tank(spot(at), key)?);
            if gap > 0 {
                scene.pour(spot(at), key, gap)?;
            }
        }
        // 成品柜换一个新的，里面原有的货随旧柜子一起没了。
        let shelf = spot(self.product.0);
        let name = scene.block(shelf)?.expect("成品柜不见了");
        scene.put(shelf, "air")?;
        scene.land()?;
        scene.put(shelf, &name)?;
        scene.beats((self.warm_ms / BEAT_MS) as usize)?;
        scene.count(shelf, self.product.1)
    }
}

/// 搭出来就能成形、达标、出货；读档后补料清柜，还会接着出。
#[test]
fn every_sample_runs_and_keeps_running_after_reopen() {
    for sample in ALL {
        let name = format!("mw-hall-{}-{}", sample.id, std::process::id());
        let dir = std::env::temp_dir().join(name);
        let preset = mw_worldgen::FLAT_PRESET;
        let built = crate::world::create(&dir, preset, |scene| sample.stage(scene));
        built.unwrap_or_else(|e| panic!("{}：{e:#}", sample.id));
        let service = crate::world::open(&dir).unwrap();
        let made = crate::world::finish(service, &dir, |scene| sample.again(scene));
        let made = made.unwrap_or_else(|e| panic!("{}：{e:#}", sample.id));
        assert!(made > 0, "{}读档后没再出货", sample.id);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
