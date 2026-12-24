//! 从 `magic_enchantment_overcharge` 拆出：`smelt_wear`、`precise_wear`、`advance` 等。

use super::*;

/// 自熔采掘一次的耐久：基础耗损加 1。
pub fn smelt_wear(base: u32) -> u32 {
    base + SMELT_EXTRA_WEAR
}

/// 精取采掘一次的耐久：基础耗损加 2。
pub fn precise_wear(base: u32) -> u32 {
    base + PRECISE_EXTRA_WEAR
}

impl Mend {
    /// 经过 `dt_ms` 毫秒；`wear` 是工具磨损，`rigid` 是可用的刚。返回修复点数。
    /// 没有谐导棒时不计时；缺刚或无磨损时停在满周期，条件恢复后立刻修复。
    pub fn advance(&mut self, dt_ms: u32, has_rod: bool, wear: &mut u32, rigid: &mut u32) -> u32 {
        if !has_rod {
            return 0;
        }
        self.acc_ms += dt_ms;
        let mut fixed = 0;
        while self.acc_ms >= MEND_PERIOD_MS {
            if *wear == 0 || *rigid == 0 {
                self.acc_ms = MEND_PERIOD_MS;
                break;
            }
            *wear -= 1;
            *rigid -= 1;
            fixed += 1;
            self.acc_ms -= MEND_PERIOD_MS;
        }
        fixed
    }
}

impl ArmorModule {
    /// 专用部位。
    pub fn piece(self) -> Piece {
        match self {
            ArmorModule::Cushion => Piece::Boots,
            ArmorModule::Gill => Piece::Helmet,
            ArmorModule::Pace => Piece::Leggings,
        }
    }
}

impl ArmorPiece {
    /// 新的一件盔甲。
    pub fn new(piece: Piece) -> ArmorPiece {
        ArmorPiece {
            piece,
            mods: Vec::new(),
        }
    }

    /// 装入模块。
    pub fn install(&mut self, m: ArmorModule) -> Result<(), ArmorError> {
        if m.piece() != self.piece {
            return Err(ArmorError::WrongPiece);
        }
        if self.mods.len() >= ARMOR_MODULE_SLOTS {
            return Err(ArmorError::Full);
        }
        self.mods.push(m);
        Ok(())
    }

    /// 摔落伤害：装了缓冲则免除。
    pub fn fall_damage(&self, base: u32) -> u32 {
        if self.mods.contains(&ArmorModule::Cushion) {
            0
        } else {
            base
        }
    }

    /// 水下呼吸时长：装了水行则 ×3。
    pub fn breath_ms(&self, base: u32) -> u32 {
        base * if self.mods.contains(&ArmorModule::Gill) {
            3
        } else {
            1
        }
    }

    /// 步行速度（千分比基准下的值）：装了疾行则 +10%，向下取整。
    pub fn walk_speed(&self, base: u32) -> u32 {
        if self.mods.contains(&ArmorModule::Pace) {
            base + base / 10
        } else {
            base
        }
    }
}
