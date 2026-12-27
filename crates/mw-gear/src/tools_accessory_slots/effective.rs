//! 从 `tools_accessory_slots` 拆出：`effective`、`covered`、`speed` 等。

use super::*;

impl Loadout {
    /// 某效果类生效的数值：同类只取最高的一件，没有则为 `None`。
    pub fn effective(&self, class: &str) -> Option<u32> {
        self.all()
            .filter(|t| t.class == class)
            .map(|t| t.value)
            .max()
    }

    /// 被同类更高数值覆盖、不生效的饰品 id（同值时先戴的生效）。
    pub fn covered(&self) -> Vec<String> {
        let mut out = Vec::new();
        for t in self.all() {
            let top = self.effective(&t.class).unwrap_or(0);
            let first = self.all().find(|u| u.class == t.class && u.value == top);
            if t.value < top || first.is_some_and(|f| f.id != t.id) {
                out.push(t.id.clone());
            }
        }
        out
    }

    /// 移动速度（千分之一单位）：基础值加上移速加成，向下取整。
    pub fn speed(&self, base_milli: u32) -> u32 {
        base_milli * (100 + self.effective(CLASS_SPEED).unwrap_or(0) - self.cost(CLASS_SPEED)) / 100
    }

    /// 起跳速度（千分之一倍率），没有弹跳件为 1000。
    pub fn jump_scale(&self) -> u32 {
        1000 + self.effective(CLASS_JUMP).unwrap_or(0) * 10
    }

    /// 是否踩得稳：不打滑、不陷脚。
    pub fn sure_footed(&self) -> bool {
        self.effective(CLASS_TREAD).is_some()
    }

    /// 挖掘效率：基础值加上挖掘加成，向下取整。
    pub fn dig_efficiency(&self, base: u32) -> u32 {
        base * (100 + self.effective(CLASS_DIG).unwrap_or(0) - self.cost(CLASS_DIG)) / 100
    }

    /// 画面亮度：夜视让亮度至少为其下限，不会调低。
    pub fn brightness(&self, base: u32) -> u32 {
        base.max(self.effective(CLASS_NIGHT).unwrap_or(0))
    }

    /// 坠落伤害：按减免百分比扣除，减半时奇数向上取整。
    pub fn fall_damage(&self, dmg: u32) -> u32 {
        let kept = dmg - dmg * self.effective(CLASS_FALL).unwrap_or(0) / 100;
        kept + kept * self.cost(CLASS_FALL) / 100
    }

    /// 熔岩与着火伤害减免百分比。
    pub fn fire_resist(&self) -> u32 {
        self.effective(CLASS_FIRE).unwrap_or(0)
    }

    /// 是否戴着谐盾护符。
    pub fn shielded(&self) -> bool {
        self.effective(CLASS_SHIELD).is_some()
    }

    /// 方块交互距离加成（格），没有远伸饰品为 0。
    pub fn reach_bonus(&self) -> u32 {
        self.effective(CLASS_REACH).unwrap_or(0)
    }

    /// 是否戴着滋养护符。
    pub fn nourished(&self) -> bool {
        self.effective(CLASS_NOURISH).is_some()
    }

    /// 水下呼吸时长百分比倍率（默认 100）。
    pub fn breath_scale_pct(&self) -> u32 {
        self.effective(CLASS_BREATH).unwrap_or(100)
    }

    /// 按呼吸装备倍率折算后的憋气上限（毫秒）。
    pub fn breath_ms(&self, base: u32) -> u32 {
        (u64::from(base) * u64::from(self.breath_scale_pct()) / 100).min(u64::from(u32::MAX)) as u32
    }

    /// 吸取半径（格），没有吸取饰品为 0。
    pub fn pull_radius(&self) -> u32 {
        self.effective(CLASS_PULL).unwrap_or(0)
    }

    /// 在吸取半径内（含边界、球形）的掉落物下标，按输入顺序。
    pub fn pulled(
        &self,
        player: (Coord, Coord, Coord),
        drops: &[(Coord, Coord, Coord)],
    ) -> Vec<usize> {
        let r = i64::from(self.pull_radius());
        let d2 = |p: &(Coord, Coord, Coord)| {
            mw_coord::dist_sq([p.0, p.1, p.2], [player.0, player.1, player.2])
        };
        let hit = |p: &(Coord, Coord, Coord)| r > 0 && d2(p) <= r * r;
        (0..drops.len()).filter(|&i| hit(&drops[i])).collect()
    }
}
