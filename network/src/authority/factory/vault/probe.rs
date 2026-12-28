//! 探针读数与准星状况：接没接上、本网通道用量、没接上的设备位置。

use super::super::FactoryHost;
use mw_coord::Coord;
use mw_world::BlockPos;

/// 没接上通道的设备最多列出几台。
const SHOWN: usize = 4;

impl FactoryHost {
    /// `pos` 处线缆断面的掩码。
    pub(in crate::authority) fn vault_cut(&self, pos: [Coord; 3]) -> u8 {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        self.vault.as_ref().map_or(0, |v| v.net.site().cut_mask(at))
    }

    /// `center` 周围有断面的线缆。
    pub(in crate::authority) fn vault_cuts(
        &self,
        [x, y, z]: [Coord; 3],
        radius: i32,
    ) -> Vec<([Coord; 3], u8)> {
        let Some(v) = self.vault.as_ref() else {
            return Vec::new();
        };
        let near = v.net.site().cuts_near(BlockPos::new(x, y, z), radius);
        near.into_iter()
            .map(|(p, m)| ([p.x, p.y, p.z], m))
            .collect()
    }

    /// 准星看着库网方块时回的状况，编成查询回复；别的方块为 `None`。
    pub(in crate::authority) fn vault_status_card(&self, pos: [Coord; 3]) -> Option<Vec<u8>> {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let v = self.vault.as_ref()?;
        let lines = v.net.status_lines(at, &v.items, &self.mirror, &v.blocks)?;
        Some(mw_vault_host::encode_status(&lines))
    }

    /// `pos` 处的探针读数；服务端没装库网返回 `None`。
    pub(in crate::authority) fn vault_probe(&mut self, pos: [Coord; 3]) -> Option<String> {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let net = &self.vault.as_ref()?.net;
        let site = net.site();
        if site.role_at(at).is_none() {
            return Some("这里不是库网的线缆、控制核或设备".into());
        }
        let v = self.vault.as_ref()?;
        let mut lines = v.net.status_lines(at, &v.items, &self.mirror, &v.blocks)?;
        if let Some(usage) = site.usage_at(at) {
            let places: Vec<String> = usage
                .offline
                .iter()
                .take(SHOWN)
                .filter_map(|&id| site.device_pos(id))
                .map(|p| format!("({}, {}, {})", p.x, p.y, p.z))
                .collect();
            if !places.is_empty() {
                lines.push(format!("没接上的在 {}", places.join(" ")));
            }
        }
        Some(lines.join(" · "))
    }
}
