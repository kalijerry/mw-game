//! 创造快捷栏预设库：保存与热键切换 9 套独立快捷栏组合，带严格有界校验防畸形配置 OOM/越界。
//!
//! 使用零依赖的确定性行格式持久化（见 `codec.rs`），避免深度嵌套解析开销。

mod codec;

use crate::game::VoxelGame;
use crate::remote::RemoteCmd;
use crate::survival::{Mode, Survival};
use mw_items::player::HOTBAR;
use std::collections::BTreeMap;

pub use codec::{decode_slot, encode_slot, validate_slot};

/// 预设库槽位总数（对应热键 1..=9）。
pub const PRESET_COUNT: usize = 9;
/// 预设文件允许的最大字节数（读取前强校验防 OOM）。
pub const MAX_PRESET_FILE_BYTES: usize = 128 * 1024;
/// 单个物品槽位允许的附加数据键上限。
pub const MAX_PRESET_DATA_FIELDS: usize = 32;
/// 单个物品槽位附加数据解码后的总字节上限。
pub const MAX_PRESET_DATA_BYTES: usize = 32 * 1024;
/// 稳定物品键允许的最大字节数。
pub const MAX_ITEM_KEY_BYTES: usize = 128;
const PRESET_HEADER: &str = "mw-hotbar-presets-v1";
const PALETTE_TRASH: u8 = 3;
const PALETTE_FILL: u8 = 4;

/// 预设库中的单个快捷栏格。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresetSlot {
    /// 稳定物品键名（如 `"stone"`）。
    pub item: String,
    /// 数量（须 >= 1，载入时按物品表 `max_stack` 钳制）。
    pub count: u32,
    /// 可选附加数据（键名到小写十六进制字节）。
    pub data: Option<BTreeMap<String, String>>,
}

/// 9 套独立创造快捷栏预设。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotbarPresets {
    pub(crate) presets: Vec<Vec<Option<PresetSlot>>>,
}

impl Default for HotbarPresets {
    fn default() -> Self {
        Self::empty()
    }
}

impl HotbarPresets {
    /// 创建 9 套空预设。
    pub fn empty() -> Self {
        Self {
            presets: vec![vec![None; HOTBAR]; PRESET_COUNT],
        }
    }

    /// 某套预设是否全部为空。
    pub fn is_empty_preset(&self, index: usize) -> bool {
        self.presets
            .get(index)
            .is_none_or(|bar| bar.iter().all(Option::is_none))
    }

    /// 只读查看指定预设槽（`0..9`）。
    pub fn preset(&self, index: usize) -> Option<&[Option<PresetSlot>]> {
        self.presets.get(index).map(Vec::as_slice)
    }

    /// 将当前创造模式快捷栏保存到 `index`（`0..9`）。非创造模式一律拒绝。
    pub fn save_slot(&mut self, index: usize, s: &Survival<'_>) -> Result<(), String> {
        if s.mode != Mode::Creative {
            return Err(crate::i18n::tr("build_qol.preset.creative_only"));
        }
        if index >= PRESET_COUNT {
            return Err("预设编号越界".into());
        }
        let mut bar = Vec::with_capacity(HOTBAR);
        for i in 0..HOTBAR {
            bar.push(s.inv.inv.get(i).and_then(|st| encode_slot(s.items, st)));
        }
        self.presets[index] = bar;
        Ok(())
    }

    /// 将 `index`（`0..9`）预设切换回创造模式快捷栏。非创造模式严格拒绝且不发任何远程命令。
    pub fn load_slot(
        &self,
        index: usize,
        game: &mut VoxelGame,
        s: &mut Survival<'_>,
    ) -> Result<usize, String> {
        if s.mode != Mode::Creative {
            return Err(crate::i18n::tr("build_qol.preset.creative_only"));
        }
        let Some(bar) = self.presets.get(index) else {
            return Err("预设编号越界".into());
        };
        if bar.iter().all(Option::is_none) {
            return Err(crate::i18n::tr_args(
                "build_qol.preset.empty",
                &[("slot", &(index + 1).to_string())],
            ));
        }
        let remote = game.remote_inv_ready();
        let mut loaded = 0usize;
        for (slot, entry) in bar.iter().enumerate() {
            let decoded = entry.as_ref().and_then(|e| decode_slot(s.items, e));
            if remote {
                if let Ok(slot_u16) = u16::try_from(slot) {
                    if let Some(st) = decoded {
                        if st.data.is_none() {
                            s.inv
                                .inv
                                .set(slot, Some(st.with_count(s.items.max_stack(st.item))));
                            game.push_remote_use(RemoteCmd::Palette {
                                item: st.item.0,
                                button: PALETTE_FILL,
                            });
                            game.push_remote_use(RemoteCmd::Inv {
                                kind: 0,
                                slot: slot_u16,
                                slot2: 0,
                                button: 0,
                            });
                            game.push_remote_use(RemoteCmd::Palette {
                                item: 0,
                                button: PALETTE_TRASH,
                            });
                            loaded += 1;
                        }
                    } else if s.inv.inv.get(slot).is_some() {
                        s.inv.inv.set(slot, None);
                        s.inv.cursor.0 = None;
                        game.push_remote_use(RemoteCmd::Palette {
                            item: 0,
                            button: PALETTE_TRASH,
                        });
                        game.push_remote_use(RemoteCmd::Inv {
                            kind: 0,
                            slot: slot_u16,
                            slot2: 0,
                            button: 0,
                        });
                        game.push_remote_use(RemoteCmd::Palette {
                            item: 0,
                            button: PALETTE_TRASH,
                        });
                    }
                }
            } else {
                s.inv.inv.set(slot, decoded);
                if decoded.is_some() {
                    loaded += 1;
                }
            }
        }
        Ok(loaded)
    }
}
