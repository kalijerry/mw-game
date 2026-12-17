use super::{Block, Cell, Deserialize, Serialize, World};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Face {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
}

impl Face {
    // This order also defines the six serialized port entries on each device.
    pub const ALL: [Face; 6] = [
        Self::Front,
        Self::Back,
        Self::Left,
        Self::Right,
        Self::Top,
        Self::Bottom,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        ["正面", "背面", "左面", "右面", "顶面", "底面"][self.index()]
    }

    pub(super) fn neighbor(self, [x, y, z]: Cell) -> Cell {
        match self {
            Self::Front => [x, y, z + 1],
            Self::Back => [x, y, z - 1],
            Self::Left => [x - 1, y, z],
            Self::Right => [x + 1, y, z],
            Self::Top => [x, y + 1, z],
            Self::Bottom => [x, y - 1, z],
        }
    }

    pub(super) fn opposite(self) -> Face {
        Self::ALL[self.index() ^ 1]
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Channel {
    Item,
    Power,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Off,
    Input,
    Output,
    Both,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Input => "输入",
            Self::Output => "输出",
            Self::Both => "输入/输出",
        }
    }

    pub(super) fn receives(self) -> bool {
        matches!(self, Self::Input | Self::Both)
    }

    pub(super) fn sends(self) -> bool {
        matches!(self, Self::Output | Self::Both)
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Change {
    Next,
    Previous,
    Disable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machine {
    pub cell: Cell,
    pub block: Block,
    pub items: [Mode; 6],
    pub power: [Mode; 6],
    pub neighbors: [Option<Block>; 6],
}

fn supported(block: Block, channel: Channel) -> &'static [Mode] {
    use Block::*;
    use Channel::*;
    use Mode::*;
    match (block, channel) {
        (Generator, Power) | (Press, Item) => &[Off, Output],
        (Press | Assembler, Power) | (Warehouse, Item) => &[Off, Input],
        (Assembler, Item) => &[Off, Input, Output, Both],
        _ => &[Off],
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    block: Block,
    items: [Mode; 6],
    power: [Mode; 6],
}

// Each workshop owns exactly one of each device. Its profile stays with the
// device even while removed. Undo only affects blocks, never the profile.
const DEVICES: [Block; 4] = [
    Block::Generator,
    Block::Press,
    Block::Assembler,
    Block::Warehouse,
];

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Ports([Profile; 4]);

impl Default for Ports {
    fn default() -> Self {
        Self(DEVICES.map(|block| {
            let defaults = |channel| [*supported(block, channel).last().unwrap(); 6];
            Profile {
                block,
                items: defaults(Channel::Item),
                power: defaults(Channel::Power),
            }
        }))
    }
}

impl Ports {
    pub(super) fn valid(&self) -> bool {
        self.0.iter().zip(DEVICES).all(|(p, b)| {
            p.block == b
                && p.items
                    .iter()
                    .all(|m| supported(b, Channel::Item).contains(m))
                && p.power
                    .iter()
                    .all(|m| supported(b, Channel::Power).contains(m))
        })
    }

    fn profile(&self, block: Block) -> Option<&Profile> {
        self.0.iter().find(|p| p.block == block)
    }
}

impl World {
    pub fn machine(&self, cell: Cell) -> Option<Machine> {
        let block = *self.blocks.get(&cell)?;
        let profile = self.ports.profile(block)?;
        Some(Machine {
            cell,
            block,
            items: profile.items,
            power: profile.power,
            neighbors: Face::ALL.map(|face| self.blocks.get(&face.neighbor(cell)).copied()),
        })
    }

    pub fn change_face(
        &mut self,
        cell: Cell,
        channel: Channel,
        face: Face,
        change: Change,
    ) -> Result<(), String> {
        let block = self.blocks.get(&cell).ok_or("设备已移除")?;
        let profile = self
            .ports
            .0
            .iter_mut()
            .find(|p| p.block == *block)
            .ok_or("请选择设备")?;
        let modes = supported(*block, channel);
        if modes.len() == 1 {
            return Err("设备不支持此通道".into());
        }
        let mode = match channel {
            Channel::Item => &mut profile.items[face.index()],
            Channel::Power => &mut profile.power[face.index()],
        };
        let i = modes.iter().position(|m| m == mode).unwrap();
        let next = match change {
            Change::Next => modes[(i + 1) % modes.len()],
            Change::Previous => modes[(i + modes.len() - 1) % modes.len()],
            Change::Disable => Mode::Off,
        };
        if next != *mode {
            *mode = next;
            self.reconnect();
        }
        Ok(())
    }

    pub(super) fn port(&self, cell: Cell, kind: Block, face: Face) -> Mode {
        let Some(p) = self.blocks.get(&cell).and_then(|&b| self.ports.profile(b)) else {
            return Mode::Off;
        };
        match kind {
            Block::Pipe => p.items[face.index()],
            Block::Cable => p.power[face.index()],
            _ => Mode::Off,
        }
    }
}
