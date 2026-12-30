//! 铭刻附魔桌面适配层：桥接 `VoxelGame::preview_enchant` / `run_enchant_op` 与三页签 `EnchantScreen`。

use super::enchant_view::{block_matches_station, build_enchant_view, station_tab};
use super::VoxelUi;
use mw_play::{EnchantOp, EnchantStation, Reject, VoxelGame};
use mw_ui::enchant_screen::{EnchantCmd, EnchantTab, ReforgeMode};
use mw_ui::i18n::tr;
use mw_ui::UiAction;
use mw_world::BlockPos;

/// 已打开的铭刻附魔窗口会话状态。
pub(super) struct Open {
    pub(super) pos: BlockPos,
    pub(super) station: EnchantStation,
    pub(super) tab: EnchantTab,
    pub(super) target_slot: Option<usize>,
    pub(super) secondary_slot: Option<usize>,
    pub(super) reforge_mode: ReforgeMode,
    pub(super) selected_affix: Option<String>,
    pub(super) locked_affixes: Vec<String>,
    pub(super) feedback: Option<(bool, String)>,
}

fn reject_text(err: Reject) -> String {
    match err {
        Reject::Invalid(msg) => msg.to_owned(),
        Reject::Conflict => tr("ui.enchant.err.mutex"),
        Reject::Missing => tr("ui.enchant.err.missing"),
        _ => tr("ui.enchant.err.invalid"),
    }
}

impl VoxelUi {
    /// 打开指定附魔设施对应的三页签界面，自动切至设施默认页签。
    pub fn open_enchant(&mut self, game: &VoxelGame, pos: BlockPos, station: EnchantStation) {
        let held = self.ui.player().selected;
        let auto_target = self
            .ui
            .player()
            .inv
            .get(held)
            .filter(|s| self.ui.items().enchant_target(s.item).is_some())
            .map(|_| held);
        let open = Open {
            pos,
            station,
            tab: station_tab(station),
            target_slot: auto_target,
            secondary_slot: None,
            reforge_mode: ReforgeMode::Imprint,
            selected_affix: None,
            locked_affixes: Vec::new(),
            feedback: None,
        };
        let view = build_enchant_view(
            game,
            &open,
            self.ui.items(),
            self.ui.player(),
            self.ui.mode(),
        );
        self.enchant = Some(open);
        self.ui.ui.open_enchant(view);
        self.ui.notify(UiAction::Opened);
    }

    /// 每帧刷新已打开的附魔界面；若设施方块被拆则自动关闭。
    pub(super) fn refresh_enchant(&mut self, game: &VoxelGame) {
        let Some(open) = self.enchant.as_ref() else {
            return;
        };
        if !self.ui.ui.enchant_open() {
            self.enchant = None;
            return;
        }
        if !block_matches_station(game, open.pos, open.station) {
            self.enchant = None;
            self.ui.ui.close();
            self.ui.notify(UiAction::Closed);
            return;
        }
        let view = build_enchant_view(
            game,
            open,
            self.ui.items(),
            self.ui.player(),
            self.ui.mode(),
        );
        self.ui.ui.set_enchant_view(view);
    }

    /// 执行来自铭刻附魔界面的交互或原子事务命令，并即时刷新视图。
    pub fn apply_enchant(&mut self, game: &mut VoxelGame, cmd: EnchantCmd) {
        let Some(mut open) = self.enchant.take() else {
            return;
        };
        let arr_pos = [open.pos.x, open.pos.y, open.pos.z];
        let op = match cmd {
            EnchantCmd::SwitchTab(tab) => {
                open.tab = tab;
                open.feedback = None;
                None
            }
            EnchantCmd::SelectTarget(slot) => {
                open.target_slot = slot;
                open.selected_affix = None;
                open.locked_affixes.clear();
                open.feedback = None;
                None
            }
            EnchantCmd::SelectSecondary(slot) => {
                open.secondary_slot = slot;
                open.selected_affix = None;
                open.feedback = None;
                None
            }
            EnchantCmd::SetReforgeMode(mode) => {
                open.reforge_mode = mode;
                open.selected_affix = None;
                open.feedback = None;
                None
            }
            EnchantCmd::SelectAffix(id) => {
                open.selected_affix = Some(id);
                open.feedback = None;
                None
            }
            EnchantCmd::ToggleReforgeLock(id) => {
                if let Some(pos) = open.locked_affixes.iter().position(|l| l == &id) {
                    open.locked_affixes.remove(pos);
                } else if open.locked_affixes.len() < mw_items::enchant::MAX_LOCKED_ENTRIES {
                    open.locked_affixes.push(id);
                }
                open.feedback = None;
                None
            }
            EnchantCmd::Inscribe { slot, route_index } => Some(EnchantOp::Inscribe {
                table_pos: arr_pos,
                slot,
                route_index,
                world_seed: game.seed() as u64,
            }),
            EnchantCmd::Retune => Some(EnchantOp::Retune { table_pos: arr_pos }),
            EnchantCmd::ApplyReforge {
                mode,
                dst_slot,
                src_slot,
                entry_id,
            } => match mode {
                ReforgeMode::Imprint => Some(EnchantOp::Imprint {
                    forge_pos: arr_pos,
                    src_slot: dst_slot,
                    entry_id,
                }),
                ReforgeMode::Upgrade => Some(EnchantOp::Upgrade {
                    forge_pos: arr_pos,
                    dst_slot,
                    src_slot,
                    entry_id,
                }),
                ReforgeMode::Transfer => Some(EnchantOp::Transfer {
                    forge_pos: arr_pos,
                    dst_slot,
                    src_slot,
                    entry_id,
                }),
                ReforgeMode::Pool => None,
            },
            EnchantCmd::Cleanse { slot, entry_id } => Some(EnchantOp::Cleanse {
                basin_pos: arr_pos,
                slot,
                entry_id,
            }),
            EnchantCmd::Extract { slot, entry_id } => Some(EnchantOp::Extract {
                basin_pos: arr_pos,
                src_slot: slot,
                entry_id,
            }),
        };

        // 联机时交给服务端结算，窗口随背包与历练更新；本机不铭刻，没送出去就直接报错。
        if let Some(op) = op {
            if !game.send_enchant_op(&op) {
                open.feedback = Some((false, reject_text(Reject::Invalid("远程局不执行本地铭刻"))));
            }
        }

        let view = build_enchant_view(
            game,
            &open,
            self.ui.items(),
            self.ui.player(),
            self.ui.mode(),
        );
        self.ui.ui.set_enchant_view(view);
        self.enchant = Some(open);
    }
}
