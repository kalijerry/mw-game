//! 带状态变体的绑定方块（如朝向）：同一族换变体不拆站点，收朝向的站点在放置时拿到变体序号。

use crate::site_host::{SiteBinding, SiteHost};
use mw_world::{BlockId, BlockPos};

impl SiteHost {
    /// 与 `block` 同一状态族里序号为 `index` 的变体；`block` 没有状态时为 `None`。
    pub fn variant_of(&self, block: BlockId, index: u8) -> Option<BlockId> {
        self.families
            .iter()
            .find(|f| f.contains(&block))?
            .get(usize::from(index))
            .copied()
    }

    pub(crate) fn same_family(&self, a: BlockId, b: BlockId) -> bool {
        self.families
            .iter()
            .any(|f| f.contains(&a) && f.contains(&b))
    }

    /// 为放下的 `block` 建站点：有状态族的方块先带变体序号；多数站点不分朝向、不收参数，
    /// 被拒就改用绑定里写的参数。两次都被拒时返回后一次的原因。
    pub(crate) fn place(
        &mut self,
        block: BlockId,
        binding: &SiteBinding,
        pos: BlockPos,
    ) -> Result<(), String> {
        let turn = self
            .families
            .iter()
            .find_map(|f| f.iter().position(|&v| v == block));
        if let Some(i) = turn {
            if self
                .command(binding.target, "place", pos, &i.to_string())
                .is_ok()
            {
                return Ok(());
            }
        }
        self.command(binding.target, "place", pos, binding.place_args)?;
        Ok(())
    }
}
