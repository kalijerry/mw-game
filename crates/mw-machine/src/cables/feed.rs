//! 一台机器的动力从哪来：贴着的电缆、带着它的传动，还是什么都没接。

use super::drive::{Drives, Part};
use super::CableMap;
use crate::Factory;
use mw_world::{BlockPos, Face};

/// 见 [`Factory::power_feed`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feed {
    Cable,
    /// 水轮、风机或轴系发动机带着，或贴着传动件。
    Drive,
    Nothing,
}

impl CableMap {
    /// `cells` 是机器占的全部格子，`node` 是它接线后所在的节点。
    fn feed(
        &self,
        cells: &[BlockPos],
        node: Option<usize>,
        cable: impl Fn(BlockPos) -> bool,
    ) -> Feed {
        let around = || {
            cells
                .iter()
                .flat_map(|c| Face::ALL.into_iter().map(move |f| c.neighbor(f)))
        };
        if around().any(cable) {
            Feed::Cable
        } else if around().any(|p| self.drives.is_part_at(p))
            || node.is_some_and(|n| self.shares_drive(n))
        {
            Feed::Drive
        } else {
            Feed::Nothing
        }
    }

    fn shares_drive(&self, node: usize) -> bool {
        let Some(layout) = self.layout.as_ref() else {
            return false;
        };
        let mut sources = self.drives.sources();
        sources.any(|p| layout.attach.get(&p) == Some(&node))
    }
}

impl Drives {
    /// Whether any drive part sits at `pos`.
    pub(super) fn is_part_at(&self, pos: BlockPos) -> bool {
        self.at.contains_key(&pos)
    }

    /// Every wheel, hub and engine.
    pub(super) fn sources(&self) -> impl Iterator<Item = BlockPos> + '_ {
        let turns = |p: &Part| matches!(p, Part::Source | Part::Engine);
        self.at.iter().filter(move |e| turns(e.1)).map(|e| *e.0)
    }
}

impl Factory {
    /// `pos` 处机器（主格）接的是哪种动力。
    pub fn power_feed(&self, pos: BlockPos) -> Feed {
        let mut cells: Vec<BlockPos> = self.machines.bodies.cells(pos).collect();
        cells.push(pos);
        let cable = |p| self.cable_node(p).is_some();
        self.cables.feed(&cells, self.terminal_node(pos), cable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{coord, BlockDef, Registry};

    #[test]
    fn a_cable_wins_over_a_shaft_and_bare_machines_have_neither() {
        let at = |x| BlockPos::new(coord(x), 0, 0);
        let mut reg = Registry::new();
        let shaft = reg.register(BlockDef::solid("base:shaft", 1)).unwrap();
        let mut map = CableMap::default();
        map.register_drive_shaft(shaft, 0);
        assert_eq!(map.feed(&[at(0)], None, |_| false), Feed::Nothing);
        map.drives.set(at(1), shaft);
        assert_eq!(map.feed(&[at(0)], None, |_| false), Feed::Drive);
        assert_eq!(map.feed(&[at(0)], None, |p| p == at(-1)), Feed::Cable);
    }
}
