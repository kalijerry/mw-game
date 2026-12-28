//! 一格库网方块现在的状况，用大白话写给玩家：接没接上、差什么、挨着什么。
//!
//! 离线提示、准星卡片、扳手探针和放卡窗口都用这里的文字，几处说法一致。库网本身不耗电。

use crate::{Role, VaultNet, Verdict};
use mw_items::ItemRegistry;
use mw_vault::channels::{Capacity, DeviceKind, Rules};
use mw_vault::compute::capacity;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 准星查询回复的开头，和机器、储罐等窗口内容区分开。
const MAGIC: &[u8; 4] = b"MWVS";

/// 把状况行编成准星查询的回复。
pub fn encode_status(lines: &[String]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(lines.join("\n").as_bytes());
    out
}

/// 解开 [`encode_status`] 的结果；不是状况回复时为 `None`。
pub fn decode_status(data: &[u8]) -> Option<Vec<String>> {
    let text = std::str::from_utf8(data.strip_prefix(MAGIC.as_slice())?).ok()?;
    Some(text.lines().map(str::to_owned).collect())
}

/// 方块名或物品键的显示名；物品表里没有的原样给出。
fn title(items: &ItemRegistry, key: &str) -> String {
    let short = key.strip_prefix("base:").unwrap_or(key);
    // 朝向后缀不是物品键的一部分。
    let short = short.split(':').next().unwrap_or(short);
    let found = items.id(short).map(|id| items.get(id).name.clone());
    found.unwrap_or_else(|| short.to_owned())
}

fn names(list: &[mw_items::ItemId], items: &ItemRegistry) -> String {
    let each = list.iter().map(|&id| title(items, &items.get(id).key));
    each.collect::<Vec<_>>().join("、")
}

/// 六个方向里挨着的方块名（不含 `base:`）。
fn around<'a>(
    world: &'a dyn BlockAccess,
    blocks: &'a dyn BlockRegistry,
    at: BlockPos,
) -> impl Iterator<Item = &'a str> {
    crate::sides::SIDES.into_iter().filter_map(move |d| {
        let def = blocks.def(world.block(at.offset(d))?)?;
        Some(def.name.strip_prefix("base:").unwrap_or(&def.name))
    })
}

impl VaultNet {
    /// `pos` 处设备没接上网络时的原因和数量；接上了或不占通道时为 `None`。
    pub fn offline_reason(&self, pos: BlockPos) -> Option<String> {
        let site = self.site();
        let verdict = site.verdicts().get(&pos)?;
        let usage = site.usage_at(pos);
        let count = usage.as_ref().map(|u| {
            let want = u.used as usize + u.offline.len();
            format!("设备 {want}/{}", u.total)
        });
        let count = count.unwrap_or_default();
        Some(match verdict {
            Verdict::Online { .. } => return None,
            Verdict::Unreachable => "没接上库网：六个面都没有挨着线缆或枢纽核".into(),
            Verdict::NeedsController => {
                let small = Rules::default().total(0);
                format!("没接上库网：{count}，没有枢纽核的小网最多 {small} 台，接一块枢纽核")
            }
            Verdict::NoChannel => format!("没接上库网：{count}，通道满了，再接一块枢纽核"),
        })
    }

    /// `pos` 处库网方块的状况行；不是库网方块时为 `None`。
    pub fn status_lines(
        &self,
        pos: BlockPos,
        items: &ItemRegistry,
        world: &dyn BlockAccess,
        blocks: &dyn BlockRegistry,
    ) -> Option<Vec<String>> {
        let site = self.site();
        let role = site.role_at(pos)?;
        let usage = site.usage_at(pos);
        let mut lines = Vec::new();
        match self.offline_reason(pos) {
            Some(reason) => lines.push(reason),
            None => {
                if let Some(u) = &usage {
                    // 线缆和控制核自己不占通道，不说“已接上”。
                    let joined = matches!(role, Role::Device(_));
                    let head = if joined { "已接上，" } else { "" };
                    lines.push(format!("库网：{head}通道已用 {}/{}", u.used, u.total));
                }
            }
        }
        if let Some(n) = usage.map(|u| u.offline.len()).filter(|&n| n > 0) {
            if site.online(pos) || !matches!(role, Role::Device(_)) {
                lines.push(format!("这张网还有 {n} 台设备没接上"));
            }
        }
        let name = blocks.def(world.block(pos)?)?.name.clone();
        match name.strip_prefix("base:").unwrap_or(&name) {
            "vault_port_feed" => {
                lines.push(match crate::providers::neighbor(world, blocks, pos) {
                    Some(n) => format!("送料给：{}", title(items, &n)),
                    None => "旁边没有机器：供料口要挨着一台机器".into(),
                });
                lines.extend(self.queue_line(pos));
            }
            "vault_assembler" => lines.extend(self.queue_line(pos)),
            "vault_port_in" => {
                let found = around(world, blocks, pos)
                    .find(|n| mw_mod_containers::hopper::port(&format!("base:{n}")).is_some());
                lines.push(match found {
                    Some(n) => format!("把{}里的东西收进库网", title(items, n)),
                    None => "旁边没有箱子或熔炉；成批机器挨着时收它的出料".into(),
                });
                let list = self.port_items(pos);
                if !list.is_empty() {
                    let rule = if self.port_inverted(pos) {
                        "不收"
                    } else {
                        "只收"
                    };
                    lines.push(format!("{rule}：{}", names(list, items)));
                }
            }
            "vault_port_out" => lines.push(match self.port_items(pos) {
                [] => "还没指定物品：拿着要送的东西右键它".into(),
                list => format!("往旁边的箱子或机器里送：{}", names(list, items)),
            }),
            "vault_wireless_point" => lines.push(format!("覆盖半径 {} 格", self.point_radius(pos))),
            "vault_port_ext" => {
                let chests = around(world, blocks, pos).filter(|n| n.starts_with("chest"));
                lines.push(match chests.count() {
                    0 => "旁边没有箱子：终端看不到任何外部东西".into(),
                    n => format!("旁边 {n} 个箱子，终端里能直接看到和取用"),
                });
            }
            _ => {}
        }
        Some(lines)
    }

    /// 装配台和供料口所在分区能同时做几张订单。
    fn queue_line(&self, pos: BlockPos) -> Option<String> {
        let site = self.site();
        if site.role_at(pos) != Some(Role::Device(DeviceKind::Feed)) || !site.online(pos) {
            return None;
        }
        let key = site.zone_key(pos)?;
        let zone = site.zones().into_iter().find(|z| z.key == key)?;
        let slots = capacity(zone.supply).slots;
        Some(format!("能同时做 {slots} 张订单，接处理核可以更多"))
    }
}
