//! 生存模式逐个物品放置：手持物品对着地面右键，必须真的放下方块并消耗一件。

use super::Audit;
use crate::survival::Mode;
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord, AIR};

/// 研究没做完时放置被拒的提示开头。
const LOCKED: &str = "需要先完成研究";
/// 本地服务对放置拒绝的统一外层前缀。
const PLACE_REJECTED: &str = "放置被拒绝：";

impl Audit {
    /// 背包里某物品的总数。
    pub(crate) fn held_count(&self) -> u32 {
        let inv = self.vui.ui.player();
        (0..inv.inv.len())
            .filter_map(|i| inv.inv.get(i))
            .map(|s| s.count)
            .sum()
    }

    /// 背包里这一种物品的个数。前面放过的箱子被指令拿掉后会掉回来、晚一步捡进背包，
    /// 所以看扣没扣只能数手里放的这一种。
    fn held_of(&self, key: &str) -> u32 {
        let inv = self.vui.ui.player();
        (0..inv.inv.len())
            .filter_map(|i| inv.inv.get(i))
            .filter(|s| self.game.items().get(s.item).key == key)
            .map(|s| s.count)
            .sum()
    }

    /// 逐个“有对应方块”的物品放置一次，再清掉。
    pub fn placement(&mut self) -> Result<(), String> {
        self.game.set_flying(false);
        self.mode(Mode::Survival)?;
        let keys: Vec<(String, BlockId)> = self
            .game
            .items()
            .ids()
            .filter_map(|item| {
                let block = self.game.bindings().block_of(item)?;
                Some((self.game.items().get(item).key.clone(), block))
            })
            .collect();
        let feet = self.game.player().body.pos;
        let ground = BlockPos::new(
            feet.x.floor() as Coord + 2,
            feet.y.floor() as Coord - 1,
            feet.z.floor() as Coord,
        );
        let above = BlockPos::new(ground.x, ground.y + 1, ground.z);
        // 占好几格的整机要一片空地才放得下，先把前面场景留下的东西清掉。
        for (x, z) in (-1..=6).flat_map(|x| (-5..=5).map(move |z| (x, z))) {
            for y in 0..6 {
                self.put(above.offset([x, y, z]), AIR)?;
            }
        }
        let (mut bad, mut locked, mut total) = (Vec::new(), Vec::new(), 0);
        for (key, block) in keys {
            // 水平放的方块摆在地面上，不在乎具体朝向；液体、半门这类特殊物品照样要放得下。
            if self.game.registry().def(block).is_none_or(|d| d.liquid) {
                continue;
            }
            // 区域建造器虽登记成方块，右键是对框选的区域施工，不会放下自己。
            if mw_play::is_area_builder(&key) {
                continue;
            }
            if !super::listed(&key) {
                continue;
            }
            total += 1;
            self.clear_around(above)?;
            self.clear()?;
            if let Err(e) = self.give(&key, 1) {
                bad.push(format!("{key}（放不进背包：{e}）"));
                continue;
            }
            self.aim(Vec3::new(
                above.x as f32 + 0.5,
                above.y as f32,
                above.z as f32 + 0.5,
            ));
            let select = FrameInput {
                slot_key: Some(0),
                ..FrameInput::default()
            };
            self.frame(&select);
            let mut out = self.frame(&FrameInput {
                use_pressed: true,
                holds_block: true,
                ..FrameInput::default()
            });
            // 服务端认不认要等回话，拒绝的原因也随回话到。
            out.notices.extend(self.sync());
            let placed = self.game.block(above).is_some_and(|b| b != AIR);
            let gate = out.notices.iter().find(|n| {
                n.starts_with(LOCKED)
                    || n.strip_prefix(PLACE_REJECTED)
                        .is_some_and(|s| s.starts_with(LOCKED))
            });
            if let Some(why) = gate.filter(|_| !placed && self.held_of(&key) == 1) {
                locked.push(format!("{key}（{why}）"));
            } else if !placed {
                bad.push(format!("{key}（没有放下 {}）", out.notices.join("；")));
            } else if self.held_of(&key) != 0 {
                bad.push(format!("{key}（放下了但没有消耗）"));
            }
        }
        self.put(above, AIR)?;
        self.clear()?;
        let ok = bad.is_empty();
        let what = format!("生存模式放置 {total} 种方块物品，失败 {}", bad.len());
        self.check(ok, &what);
        if !locked.is_empty() {
            // 魔法物品的研究锁是规则，只列出来；别的方块被锁仍走上面的失败。
            self.ok(&format!(
                "另有 {} 种魔法方块要先完成研究才能放",
                locked.len()
            ));
        }
        for b in bad.into_iter().chain(locked) {
            self.lines.push(format!("  - {b}"));
        }
        Ok(())
    }
}
