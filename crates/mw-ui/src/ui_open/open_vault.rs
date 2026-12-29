//! 从 `ui_open` 拆出：`open_vault`、`set_vault_disks`、`set_vault_rows` 等。

use super::*;

impl Ui {
    /// 打开库网终端页。`rows` 是按默认条件查出的条目。
    /// `capacity` 是玩家主背包的格数。
    pub fn open_vault(&mut self, rows: Vec<VaultRow>, capacity: usize) {
        self.screen = Screen::Vault(Box::new(VaultScreen::new(self.size, rows, capacity)));
    }

    /// 换上终端网络的盘占用。终端页没开着时什么也不做。
    pub fn set_vault_disks(&mut self, disks: VaultDisks) {
        if let Screen::Vault(s) = &mut self.screen {
            s.set_disks(disks);
        }
    }

    /// 换上重新查询后的条目。终端页没开着时什么也不做。
    pub fn set_vault_rows(&mut self, rows: Vec<VaultRow>) {
        if let Screen::Vault(s) = &mut self.screen {
            s.set_rows(rows);
        }
    }

    /// 换上合成区的成品预览。终端页没开着时什么也不做。
    pub fn set_vault_preview(&mut self, preview: Option<VaultPreview>) {
        if let Screen::Vault(s) = &mut self.screen {
            s.set_preview(preview);
        }
    }

    /// 打开下单窗口，停在选数量。
    pub fn open_order(&mut self, item: u32) {
        self.dock.window.close();
        self.screen = Screen::Order(Box::new(OrderScreen::new(self.size, item)));
    }

    /// 下单窗口开着时取它，换计划或订单列表。
    pub fn order_screen(&mut self) -> Option<&mut OrderScreen> {
        match &mut self.screen {
            Screen::Order(s) => Some(s),
            _ => None,
        }
    }

    /// 打开工艺卡编码终端，自动注入配方查询里已知的流体清单。
    pub fn open_pattern(&mut self, items: &mw_items::ItemRegistry, status: PatternStatus) {
        self.dock.window.close();
        let mut screen = PatternScreen::new(self.size, items, status);
        let fluids = self
            .dock
            .book
            .fluids()
            .iter()
            .flat_map(|f| f.fluids_in.iter().chain(&f.fluids_out))
            .map(|(k, _)| k.clone())
            .collect();
        screen.set_fluids(fluids);
        self.screen = Screen::Pattern(Box::new(screen));
    }

    /// 换上成品预览、空白卡数量和提示。编码终端没开着时什么也不做。
    pub fn set_pattern_status(&mut self, status: PatternStatus) {
        if let Screen::Pattern(s) = &mut self.screen {
            s.set_status(status);
        }
    }

    /// 打开供料终端。
    pub fn open_providers(&mut self, groups: Vec<CardGroup>) {
        self.screen = Screen::Providers(Box::new(ProviderScreen::new(self.size, groups)));
    }

    /// 打开装配台或供料口自己的窗口；`capacity` 是背包格数。
    pub fn open_provider_home(&mut self, group: CardGroup, lines: Vec<String>, capacity: usize) {
        let screen = ProviderScreen::home(self.size, group, lines, capacity);
        self.screen = Screen::Providers(Box::new(screen));
    }

    /// 单台窗口开着时换上新内容。
    pub fn set_provider_home(&mut self, group: CardGroup, lines: Vec<String>) {
        if let Screen::Providers(s) = &mut self.screen {
            s.set_home(group, lines);
        }
    }

    /// 换上处理后的分组。供料终端没开着时什么也不做。
    pub fn set_card_groups(&mut self, groups: Vec<CardGroup>) {
        if let Screen::Providers(s) = &mut self.screen {
            s.set_groups(groups);
        }
    }

    /// 打开磁盘驱动器窗口。`disks` 按盘位顺序，空位为 `None`。
    /// 打开通用机柜窗口。
    pub fn open_cabinet(&mut self, data: CabinetData) {
        self.screen = Screen::Cabinet(Box::new(CabinetScreen::new(self.size, data)));
    }

    /// 机柜窗口开着时换上新内容。
    pub fn set_cabinet(&mut self, data: CabinetData) {
        if let Screen::Cabinet(s) = &mut self.screen {
            s.set(data);
        }
    }

    pub fn open_drive(&mut self, disks: Vec<Option<DriveDisk>>) {
        self.screen = Screen::Drive(Box::new(DriveScreen::new(self.size, disks)));
    }

    /// 换上处理后的盘位状态。驱动器窗口没开着时什么也不做。
    pub fn set_drive_disks(&mut self, disks: Vec<Option<DriveDisk>>) {
        if let Screen::Drive(s) = &mut self.screen {
            s.set_disks(disks);
        }
    }
}
