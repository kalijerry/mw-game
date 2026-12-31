//! 手里的发光方块怎么照周围：手持光源开着时，没指定颜色的走手灯火光，带颜色的各开一盏局部灯；
//! 关着时两只手取更亮的，全走手灯。

use super::{eye_of, View};
use crate::moving::glow::{block_glow, source_id, Kind};
use mw_graphics::voxel::lighting::LocalLight;
use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_world::WHITE;

/// 一只手里的发光方块。
#[derive(Clone, Copy)]
pub(super) struct Held {
    pub level: u8,
    pub color: [u8; 3],
}

impl Held {
    pub fn emission(&self) -> f32 {
        f32::from(self.level) / 15.
    }

    /// 要单独开一盏彩灯。`split` 是手持光源开没开，关着时一律走手灯。
    fn tinted(&self, split: bool) -> bool {
        split && self.color != WHITE
    }
}

pub(super) fn of(game: &VoxelGame, stack: Option<ItemStack>) -> Option<Held> {
    let block = game.bindings().block_of(stack?.item)?;
    block_glow(game, block).map(|(level, color)| Held { level, color })
}

/// 手灯火光的强度，0..1。
pub(super) fn fire(hands: [Option<Held>; 2], split: bool) -> f32 {
    let plain = hands.iter().flatten().filter(|h| !h.tinted(split));
    plain.map(Held::emission).fold(0., f32::max)
}

impl View<'_> {
    /// 手持光源开着时两只手各自的彩灯。死亡时和探照灯一样熄灭。
    pub(super) fn coloured_lights(&self, game: &VoxelGame) -> impl Iterator<Item = LocalLight> {
        let alive = self.aim.is_some();
        let at = eye_of(game);
        let hands = [(Kind::OwnMain, self.held), (Kind::OwnOff, self.off)];
        let lights = hands.map(|(kind, stack)| {
            let held = of(game, stack).filter(|h| alive && h.tinted(true))?;
            let id = source_id(kind, 0);
            Some(LocalLight::glow(id, at, held.color, held.level))
        });
        lights.into_iter().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coloured_hands_leave_the_fire_lamp_only_when_split() {
        let torch = Held {
            level: 14,
            color: WHITE,
        };
        let blue = Held {
            level: 15,
            color: [90, 190, 255],
        };
        let hands = [Some(torch), Some(blue)];
        assert_eq!(fire(hands, false), blue.emission());
        assert_eq!(fire(hands, true), torch.emission());
        assert_eq!(fire([None, Some(blue)], true), 0.);
    }
}
