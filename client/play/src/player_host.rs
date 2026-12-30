//! 玩家的模式与唯一背包，由宿主持有。
//!
//! 所有模式共用同一份 [`PlayerInv`]，切换模式只改规则不换背包。
//! 读写 `player.json` v2（兼容旧版 v1 双背包，以生存那份为准）和借给体素世界的 [`Survival`] 都从这里走。
//! 联机服务端的同类状态在 `mw-player-store`，两边共用物品表和 [`Mode`]。

use crate::survival::{Mode, Survival};
use mw_items::{save, ItemRegistry, PlayerInv, PlayerProgress};
use std::sync::Arc;

/// 载荷读取失败的原因。界面据此生成当前语言的提示。
#[derive(Debug, PartialEq, Eq)]
pub enum PlayerLoadError {
    /// 不是合法 JSON，或背包内容无法还原。
    Corrupt(String),
    /// 缺少必需字段，附字段名。
    MissingField(String),
    /// 模式名不认识。
    UnknownMode,
    /// 当前物品表缺少的稳定物品键，原文必须原样保留。
    MissingItem(String),
}

/// 当前模式与唯一背包。
pub struct PlayerHost {
    items: Arc<ItemRegistry>,
    inv: PlayerInv,
    mode: Mode,
    progress: PlayerProgress,
}

impl PlayerHost {
    /// 新玩家：空背包的生存模式。
    pub fn new(items: Arc<ItemRegistry>) -> Self {
        Self {
            items,
            inv: PlayerInv::new(),
            mode: Mode::Survival,
            progress: PlayerProgress::default(),
        }
    }

    /// 玩家历练与铭刻候选池推进序号。
    pub fn progress(&self) -> PlayerProgress {
        self.progress
    }

    /// 可写访问玩家历练与铭刻候选池推进序号。
    pub fn progress_mut(&mut self) -> &mut PlayerProgress {
        &mut self.progress
    }

    /// 覆盖玩家历练与铭刻候选池推进序号。
    pub fn set_progress(&mut self, progress: PlayerProgress) {
        self.progress = progress;
    }

    /// 当前模式。
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// 宿主装配的物品表。
    pub fn items(&self) -> &ItemRegistry {
        &self.items
    }

    /// 玩家唯一背包。
    pub fn inv(&self) -> &PlayerInv {
        &self.inv
    }

    /// 玩家唯一背包，可写。
    pub fn inv_mut(&mut self) -> &mut PlayerInv {
        &mut self.inv
    }

    /// 联机：以服务端背包与模式替换。
    pub fn adopt_server(&mut self, mode: Mode, inv: PlayerInv) {
        self.mode = mode;
        self.inv = inv;
        self.inv.sync(&self.items);
    }

    /// 切换模式，背包内容和位置保持不变。调用方负责先确认界面没有拿着指针上的物品。
    pub fn toggle_mode(&mut self) -> Mode {
        self.mode = self.mode.other();
        self.inv.sync(&self.items);
        self.mode
    }

    /// 同步模式而不更换共享背包（用于接收服务端权威四模式状态）。
    pub fn set_mode(&mut self, mode: Mode) {
        if self.mode != mode {
            self.mode = mode;
            self.inv.sync(&self.items);
        }
    }

    /// 借出背包与规则，交给体素世界按生存规则推进一帧。
    pub fn survival(&mut self) -> Survival<'_> {
        Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: self.mode,
        }
    }

    /// 回到空背包的生存模式。
    pub fn reset(&mut self) {
        *self = Self::new(self.items.clone());
        self.inv.sync(&self.items);
    }

    /// 编码为 `player.json` v2 文本（单份背包），并按需附加 `PlayerProgress`。
    pub fn encode(&self) -> String {
        save::player_file_with_progress_to_json(
            &self.items,
            self.mode.key(),
            &self.inv,
            self.progress,
        )
    }

    /// 读取 v2 或旧版 v1 文本（缺失 `progress` 字段读作全零；旧版双背包以生存为准）。失败时保持原状。
    pub fn decode(&mut self, text: &str) -> Result<(), PlayerLoadError> {
        let (mode, inv, progress) = save::player_file_with_progress_from_json(&self.items, text)?;
        let mode = Mode::from_key(&mode).ok_or(PlayerLoadError::UnknownMode)?;
        self.inv = inv;
        self.mode = mode;
        self.progress = progress;
        self.inv.sync(&self.items);
        Ok(())
    }
}

impl From<save::PlayerFileError> for PlayerLoadError {
    fn from(e: save::PlayerFileError) -> Self {
        match e {
            save::PlayerFileError::Corrupt(s) => Self::Corrupt(s),
            save::PlayerFileError::MissingField(s) => Self::MissingField(s),
            save::PlayerFileError::MissingItem(s) => Self::MissingItem(s),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host() -> PlayerHost {
        let (items, _) = crate::default_items().unwrap();
        PlayerHost::new(Arc::new(items))
    }

    #[test]
    fn toggling_keeps_one_bag_and_payload_round_trips() {
        let mut a = host();
        let stone = a.items().id("stone").unwrap();
        let dirt = a.items().id("dirt").unwrap();
        a.inv_mut()
            .inv
            .set(2, Some(mw_items::ItemStack::new(stone, 7)));
        a.inv_mut().select(2);
        assert_eq!(a.toggle_mode(), Mode::Creative);
        assert_eq!(a.inv().inv.get(2), Some(mw_items::ItemStack::new(stone, 7)));
        assert_eq!(a.inv().selected, 2);
        a.survival().give_all([mw_items::ItemStack::new(dirt, 4)]);
        let text = a.encode();
        let mut b = host();
        b.decode(&text).unwrap();
        assert_eq!(b.mode(), Mode::Creative);
        assert_eq!(b.inv().inv.get(2), Some(mw_items::ItemStack::new(stone, 7)));
        assert_eq!(b.inv().inv.count(dirt), 4);
        assert_eq!(b.toggle_mode(), Mode::Survival);
        assert_eq!(b.inv().inv.get(2), Some(mw_items::ItemStack::new(stone, 7)));
        assert_eq!(b.inv().inv.count(dirt), 4);
        assert_eq!(b.inv().selected, 2);
    }

    #[test]
    fn bad_payloads_leave_the_host_unchanged() {
        let mut a = host();
        let before = a.encode();
        assert!(matches!(a.decode("{"), Err(PlayerLoadError::Corrupt(_))));
        assert_eq!(
            a.decode("{}"),
            Err(PlayerLoadError::MissingField("mode".into()))
        );
        let renamed = before.replace(r#""mode":"survival""#, r#""mode":"x""#);
        assert_ne!(renamed, before);
        assert_eq!(a.decode(&renamed), Err(PlayerLoadError::UnknownMode));
        assert_eq!(a.encode(), before);
    }
}
