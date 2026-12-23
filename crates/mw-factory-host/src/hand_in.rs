//! 玩家把手里的东西交给机器：站点肯收就进站点，否则进机器原料格。

use crate::FactoryState;
use mw_world::BlockPos;

impl FactoryState {
    /// 往 `p` 处交 `n` 个物品，返回实际收下的件数。窗口放料和进程内布景都走这里。
    pub fn hand_in(&mut self, p: BlockPos, item: &str, n: u32) -> Result<u32, String> {
        let key = item.strip_prefix("base:").unwrap_or(item);
        let id = self.industry.items().id(key);
        let id = id.ok_or_else(|| format!("未知物品 {item}"))?;
        if let Some(sites) = &mut self.sites {
            if sites.store(p, key, n)? {
                return Ok(n);
            }
        }
        self.industry
            .with_machine(p, |m| m.input.insert(id.0, n))
            .ok_or_else(|| format!("{:?} 处没有机器", [p.x, p.y, p.z]))
    }
}
