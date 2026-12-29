//! 联机的盘架、机柜、编码终端和供料终端：内容来自服务端，动作发成盘卡命令。

use super::provider::{groups, home};
use crate::voxel_ui::VoxelUi;
use mw_items::{ItemId, PlayerInv};
use mw_net::{Carried, DraftNames, GearOp, RemotePage, TerminalView, VaultOp};
use mw_play::VoxelGame;
use mw_ui::{CabinetData, CabinetPart, DriveDisk, PatternCells, PatternStatus, UiAction};
use mw_world::Coord;

fn disks(game: &VoxelGame, page: &RemotePage) -> Option<Vec<Option<DriveDisk>>> {
    let RemotePage::Drive(list) = page else {
        return None;
    };
    let disk = |d: &mw_net::RemoteDisk| {
        let id = game.items().id(&d.item)?;
        Some(DriveDisk {
            item: id.0,
            name: mw_play::i18n::item_def_name(game.items().get(id)),
            used: d.used,
            cap: d.cap,
            fluid: d.fluid,
            priority: d.priority,
            partition: d.partition,
        })
    };
    Some(list.iter().map(|d| d.as_ref().and_then(disk)).collect())
}

fn cabinet(game: &VoxelGame, page: &RemotePage) -> Option<CabinetData> {
    let RemotePage::Cabinet(c) = page else {
        return None;
    };
    let part = |name: &Option<String>| {
        let id = game.items().id(name.as_ref()?)?;
        Some(CabinetPart {
            item: id.0,
            name: mw_play::i18n::item_def_name(game.items().get(id)),
        })
    };
    Some(CabinetData {
        slots: c
            .slots
            .iter()
            .map(|parts| parts.iter().map(part).collect())
            .collect(),
        units: c.units,
        order_slots: c.order_slots,
        power: c.power,
    })
}

/// 背包里第一张空白卡所在的格。
fn blank_slot(game: &VoxelGame, inv: &PlayerInv) -> Option<usize> {
    let blank = game.items().id("vault_rcard_blank")?;
    (0..inv.inv.len()).find(|&i| inv.inv.get(i).is_some_and(|s| s.item == blank))
}

fn names(game: &VoxelGame, cells: &PatternCells) -> DraftNames {
    let cell = |c: Option<(u32, u32)>| c.map(|(k, n)| (game.items().get(ItemId(k)).key.clone(), n));
    let extra = |rows: &[(u32, u32)]| -> Vec<(String, u32)> {
        rows.iter()
            .map(|&(k, n)| (game.items().get(ItemId(k)).key.clone(), n))
            .collect()
    };
    DraftNames {
        processing: cells.processing,
        inputs: cells.inputs.map(cell),
        outputs: cells.outputs.map(cell),
        extra_inputs: extra(&cells.extra_inputs),
        extra_outputs: extra(&cells.extra_outputs),
        fluid_inputs: cells.fluid_inputs.clone(),
        fluid_outputs: cells.fluid_outputs.clone(),
    }
}

fn draft_of(cells: &PatternCells) -> mw_play::PatternDraft {
    mw_play::PatternDraft {
        processing: cells.processing,
        inputs: cells.inputs,
        outputs: cells.outputs,
        extra_inputs: cells.extra_inputs.clone(),
        extra_outputs: cells.extra_outputs.clone(),
        fluid_inputs: cells.fluid_inputs.clone(),
        fluid_outputs: cells.fluid_outputs.clone(),
    }
}

impl VoxelUi {
    fn page(&self) -> Option<&RemotePage> {
        self.online_terminal.open.as_ref()?.2.page.as_ref()
    }

    /// 网络里加背包里的空白卡。
    fn blanks(&mut self, game: &VoxelGame) -> u64 {
        let bag = self.ui.with_survival(|s| {
            let blank = game.items().id("vault_rcard_blank");
            blank.map_or(0, |id| s.inv.inv.count(id))
        });
        match self.page() {
            Some(RemotePage::Encoder { blanks }) => blanks + u64::from(bag),
            _ => u64::from(bag),
        }
    }

    pub(super) fn open_remote_page(&mut self, game: &VoxelGame, view: &TerminalView) {
        let Some(page) = view.page.as_ref() else {
            return;
        };
        if let Some((group, lines)) = home(game, page) {
            let capacity = self.ui.player().inv.len();
            self.ui.ui.open_provider_home(group, lines, capacity);
        } else if let Some(d) = disks(game, page) {
            self.ui.ui.open_drive(d);
        } else if let Some(g) = groups(game, page) {
            self.ui.ui.open_providers(g);
        } else if let Some(c) = cabinet(game, page) {
            self.ui.ui.open_cabinet(c);
        } else if let RemotePage::Encoder { blanks } = page {
            let status = PatternStatus {
                blanks: *blanks,
                ..PatternStatus::default()
            };
            self.online_terminal.pattern = status.clone();
            self.ui.ui.open_pattern(game.items(), status);
        }
    }

    /// 新内容到了，换掉开着的窗口里的数据。
    pub(super) fn update_remote_page(&mut self, game: &VoxelGame) {
        let Some(page) = self.page().cloned() else {
            return;
        };
        if let Some((group, lines)) = home(game, &page) {
            self.ui.ui.set_provider_home(group, lines);
        } else if let Some(d) = disks(game, &page) {
            self.ui.ui.set_drive_disks(d);
        } else if let Some(g) = groups(game, &page) {
            self.ui.ui.set_card_groups(g);
        } else if let Some(c) = cabinet(game, &page) {
            self.ui.ui.set_cabinet(c);
        } else {
            self.online_terminal.pattern.blanks = self.blanks(game);
            let status = self.online_terminal.pattern.clone();
            self.ui.ui.set_pattern_status(status);
        }
    }

    fn pattern_status(&mut self, game: &VoxelGame, cells: &PatternCells, message: &str) {
        let draft = draft_of(cells);
        let status = PatternStatus {
            result: game.pattern_preview(&draft),
            blanks: self.blanks(game),
            message: if message.is_empty() {
                String::new()
            } else {
                mw_ui::i18n::tr(message)
            },
        };
        self.online_terminal.pattern = status.clone();
        self.ui.ui.set_pattern_status(status);
    }

    /// 写卡：本机能看出的问题直接提示，其余发给服务端。
    fn remote_write(&mut self, game: &VoxelGame, at: [Coord; 3], cells: &PatternCells) {
        let draft = draft_of(cells);
        let has_in = cells.inputs.iter().any(Option::is_some)
            || !cells.extra_inputs.is_empty()
            || !cells.fluid_inputs.is_empty();
        let has_out = cells.outputs.iter().any(Option::is_some)
            || !cells.extra_outputs.is_empty()
            || !cells.fluid_outputs.is_empty();
        let problem = if cells.processing {
            (!has_in || !has_out).then_some("ui.pattern.incomplete")
        } else {
            game.pattern_preview(&draft)
                .is_none()
                .then_some("ui.pattern.no_recipe")
        };
        let problem = problem.or_else(|| (self.blanks(game) == 0).then_some("ui.pattern.no_blank"));
        if let Some(message) = problem {
            self.pattern_status(game, cells, message);
            return;
        }
        let blank = self.ui.with_survival(|s| blank_slot(game, s.inv));
        let op = GearOp::CardWrite {
            draft: Box::new(names(game, cells)),
            blank: blank.map(|i| i as u16),
        };
        self.online_terminal.ops.push((at, VaultOp::Gear(op)));
        self.pattern_status(game, cells, "");
    }

    /// 选中的快捷栏格里是写好的工艺卡时给出格号。
    fn held_card(&mut self, game: &VoxelGame) -> Option<u16> {
        self.ui.with_survival(|s| {
            let key = &game.items().get(s.inv.held()?.item).key;
            matches!(key.as_str(), "vault_rcard_proc" | "vault_rcard_asm")
                .then_some(s.inv.selected as u16)
        })
    }

    /// 这几种窗口的动作。返回是否处理过。
    pub(super) fn online_page_action(
        &mut self,
        game: &VoxelGame,
        at: [Coord; 3],
        action: &UiAction,
    ) -> bool {
        let held = self
            .ui
            .with_survival(|s| s.inv.held().map(|_| s.inv.selected as u16));
        let provider = |ui: &Self, group: usize| match ui.page() {
            Some(RemotePage::Providers(list)) => list.get(group).map(|g| g.pos),
            Some(RemotePage::Provider { group: g, .. }) => Some(g.pos),
            _ => None,
        };
        let op = match action {
            UiAction::PatternEdit(cells) => {
                self.pattern_status(game, cells, "");
                None
            }
            UiAction::PatternWrite(cells) => {
                self.remote_write(game, at, cells);
                None
            }
            UiAction::DriveEject { slot } => Some(GearOp::RackEject { bay: *slot as u8 }),
            UiAction::DrivePriority { slot } => Some(GearOp::DiskPriority { bay: *slot as u8 }),
            UiAction::DrivePartition { slot } => Some(GearOp::DiskPartition { bay: *slot as u8 }),
            UiAction::DriveInsert { slot } => held.map(|h| GearOp::RackInsert {
                slot: h,
                bay: *slot as u8,
                disk: Carried::default(),
            }),
            UiAction::PatternPut { group, slot } => {
                let card = self.held_card(game);
                if card.is_none() {
                    let text = mw_ui::i18n::tr("ui.provider.need_card");
                    self.online_terminal.set_notice(text);
                }
                provider(self, *group)
                    .zip(card)
                    .map(|(provider, h)| GearOp::CardInsert {
                        provider,
                        card: *slot as u8,
                        slot: h,
                        stack: Carried::default(),
                    })
            }
            UiAction::CardPut { group, slot, bag } => {
                provider(self, *group).map(|provider| GearOp::CardInsert {
                    provider,
                    card: *slot as u8,
                    slot: *bag as u16,
                    stack: Carried::default(),
                })
            }
            UiAction::CabinetClick { slot } => Some(GearOp::CabinetClick {
                socket: *slot as u8,
                slot: held,
                part: Carried::default(),
            }),
            UiAction::PatternTake { group, slot } => {
                provider(self, *group).map(|provider| GearOp::CardEject {
                    provider,
                    card: *slot as u8,
                })
            }
            _ => return false,
        };
        if let Some(op) = op {
            self.online_terminal.ops.push((at, VaultOp::Gear(op)));
        }
        true
    }
}
