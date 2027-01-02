//! 新建世界页的可选玩法包开关集合，与运行时的 `PackConfig` 解耦。

/// 新建世界时可选的编译期玩法包开关集合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackSelection {
    /// 工厂玩法包。
    pub factory: bool,
    /// 库网玩法包（启用时自动包含工厂）。
    pub vault: bool,
    /// 农耕玩法包。
    pub farm: bool,
    /// 畜牧玩法包。
    pub husbandry: bool,
    /// 战斗玩法包。
    pub combat: bool,
    /// 铁甲蒸汽海战可选玩法包（默认关闭，需工厂内容）。
    pub naval: bool,
}

impl Default for PackSelection {
    fn default() -> Self {
        Self {
            factory: true,
            vault: true,
            farm: true,
            husbandry: true,
            combat: true,
            naval: false,
        }
    }
}

impl PackSelection {
    /// 纯底座空包配置：关闭全部可选玩法包。
    pub const fn sandbox_only() -> Self {
        Self {
            factory: false,
            vault: false,
            farm: false,
            husbandry: false,
            combat: false,
            naval: false,
        }
    }

    /// 切换指定序号（0=工厂，1=库网，2=农耕，3=畜牧，4=战斗，5=海战）的开关。
    pub fn toggle(&mut self, index: usize) {
        match index {
            0 => {
                self.factory = !self.factory;
                if !self.factory {
                    self.vault = false;
                    self.naval = false;
                }
            }
            1 => {
                self.vault = !self.vault;
                self.factory |= self.vault;
            }
            2 => self.farm = !self.farm,
            3 => self.husbandry = !self.husbandry,
            4 => self.combat = !self.combat,
            5 => {
                self.naval = !self.naval;
                self.factory |= self.naval;
            }
            _ => {}
        }
    }

    /// 在建档页只显示宿主可用的选项，显示位置和开关编号可能不同。
    pub(in crate::title) fn indices(self) -> impl Iterator<Item = usize> {
        (0..6).filter(move |&index| self.get(index))
    }

    /// 读取指定序号玩法包当前是否启用。
    pub const fn get(self, index: usize) -> bool {
        match index {
            0 => self.factory,
            1 => self.vault,
            2 => self.farm,
            3 => self.husbandry,
            4 => self.combat,
            5 => self.naval,
            _ => false,
        }
    }

    /// 返回指定序号玩法包的本地化名称键。
    pub const fn label_key(index: usize) -> &'static str {
        match index {
            0 => "ui.title.pack_factory",
            1 => "ui.title.pack_vault",
            2 => "ui.title.pack_farm",
            3 => "ui.title.pack_husbandry",
            4 => "ui.title.pack_combat",
            _ => "ui.title.pack_naval",
        }
    }
}
