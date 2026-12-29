//! 电路方块的登记，以及方块编号与 [`Piece`] 的互查表。

use crate::piece::{activate, Gate, Look, Piece, Switch};
use mw_world::{Aabb, BlockDef, BlockId, BlockRegistry, Registry, StateKind, TextureLayout};
use std::collections::HashMap;

/// 亮着的信号灯的发光等级。快速翻转的灯不照亮四周，免得反复重算光照。
const LAMP_LIGHT: u8 = 14;

/// 指示灯的发光等级。
const INDICATOR_LIGHT: u8 = 5;

/// 登记信号线、开关、灯和元件，已有同名的跳过。木门和受控方块由各自的模块登记。
pub fn register_blocks(reg: &mut Registry) -> Result<(), String> {
    for piece in Piece::all() {
        let name = piece.name();
        let turned = matches!(
            piece,
            Piece::Gate(_, _, front) | Piece::Chip { front, .. } | Piece::Observer { front, .. }
            if front > 0
        );
        let foreign = matches!(
            piece,
            Piece::Door { .. }
                | Piece::Receiver(_)
                | Piece::Observer { .. }
                | Piece::SignalBlock
                | Piece::CopperBulb { .. }
                | Piece::ExtraPlate { .. }
                | Piece::TripwireHook { .. }
                | Piece::Tripwire { .. }
                | Piece::TrappedChest
                | Piece::IronDoor { .. }
                | Piece::IronTrapdoor { .. }
                | Piece::VibrationSensor { .. }
                | Piece::TunedVibrationSensor { .. }
                | Piece::ResonanceCrystal
        );
        if turned || foreign || reg.lookup(&name).is_some() {
            continue;
        }
        let look = match piece {
            Piece::Switch(s, _) => Piece::Switch(s, false),
            Piece::Gate(..) => Piece::Gate(Gate::Inverter, Look::Off, 0),
            Piece::Chip { .. } => Piece::Chip {
                set: false,
                front: 0,
            },
            Piece::Sensor(s) => Piece::Sensor(s.base()),
            Piece::Indicator(_) => piece,
            other => other,
        };
        // 小件的外形和贴图由资源包的模型给出，各种外观共用一组贴图槽；灯是整格方块，每种外观要有自己的槽。
        let textures = match reg.lookup(&look.name()).and_then(|id| reg.def(id)) {
            Some(def) => def.textures,
            None => {
                reg.texture_slots()
                    .solid(&name, TextureLayout::Cube)?
                    .textures
            }
        };
        let mut def = BlockDef::solid(&name, textures[0]);
        def.textures = textures;
        def.break_ms = 100;
        def.usable = activate(piece).is_some() || matches!(piece, Piece::Chip { .. });
        if let Piece::Lamp(look) = piece {
            def.break_ms = 500;
            def.emission = if look == Look::On { LAMP_LIGHT } else { 0 };
        } else if let Piece::Indicator(_) = piece {
            def.break_ms = 500;
            def.emission = INDICATOR_LIGHT;
        } else if let Piece::Sensor(_) = piece {
            // 传感器是整格方块。
            def.break_ms = 500;
        } else {
            // 小件不挡路也不挡视线。
            def.solid = false;
            def.opaque = false;
            def.shape = reg.intern_shape(vec![outline(piece)]);
            def.needs_support = matches!(piece, Piece::Switch(..));
        }
        match piece {
            Piece::Gate(..) | Piece::Chip { .. } => {
                reg.register_stateful(def, StateKind::Facing4)?
            }
            _ => reg.register(def)?,
        };
    }
    Ok(())
}

/// 单独在方块表末尾登记六向侦测器（常态与脉冲外观各 6 个朝向变体，各自占独立 4 槽贴图），避免扰动既有方块编号。
///
/// `StateKind::Facing6` 0 号变体侦测 `-Z`（`north`，面 5），从 `+Z`（`south`/`front`，面 4）输出脉冲；
/// 额外为面 5 分配第 4 槽，避免与 `east`/`west` 共用 `side` 槽导致背面贴图失效。
pub fn register_observer_blocks(reg: &mut Registry) -> Result<(), String> {
    for on in [false, true] {
        let name = Piece::Observer { on, front: 0 }.name();
        if reg.lookup(&name).is_some() {
            continue;
        }
        let mut slots = reg.texture_slots();
        let mut textures = slots.solid(&name, TextureLayout::Faced)?.textures;
        textures[5] = slots
            .solid(&format!("{name}_north"), TextureLayout::Cube)?
            .textures[0];
        let mut def = BlockDef::solid(&name, textures[0]);
        def.textures = textures;
        def.break_ms = 900;
        def.usable = false;
        reg.register_stateful(def, StateKind::Facing6)?;
    }
    Ok(())
}

/// 没有资源包时的外形，也是服务端用的点选范围。单位 1/32 格。
fn outline(piece: Piece) -> Aabb {
    match piece {
        Piece::Wire(_) => Aabb::new([13; 3], [19; 3]),
        Piece::Switch(Switch::Lever, _) => Aabb::new([10, 0, 8], [22, 22, 24]),
        Piece::Switch(Switch::Button, _) => Aabb::new([10, 0, 12], [22, 4, 20]),
        Piece::Switch(Switch::Plate, _) => Aabb::new([2, 0, 2], [30, 2, 30]),
        _ => Aabb::new([4, 10, 4], [28, 22, 28]),
    }
}

/// 登记六向活塞、粘性活塞、活塞臂、移动中方块、粘液块与蜂蜜块；追加在末尾且跳过已登记项，不扰动旧编号。
pub fn register_piston_blocks(reg: &mut Registry) -> Result<(), String> {
    use mw_sandbox::signal_names::{
        HONEY_BLOCK, MOVING_BLOCK, PISTON_BLOCK, PISTON_HEAD_BLOCK, SLIME_BLOCK,
        STICKY_PISTON_BLOCK,
    };
    let faced = [
        (PISTON_BLOCK, true, 500),
        (STICKY_PISTON_BLOCK, true, 500),
        (PISTON_HEAD_BLOCK, false, 500),
    ];
    for (name, opaque, break_ms) in faced {
        if reg.lookup(name).is_some() {
            continue;
        }
        let mut def = reg.texture_slots().solid(name, TextureLayout::Faced)?;
        def.opaque = opaque;
        def.break_ms = break_ms;
        reg.register_stateful(def, StateKind::Facing6)?;
    }
    let single = [
        (MOVING_BLOCK, false, false, mw_world::UNBREAKABLE),
        (SLIME_BLOCK, false, true, 50),
        (HONEY_BLOCK, false, true, 50),
    ];
    for (name, opaque, translucent, break_ms) in single {
        if reg.lookup(name).is_some() {
            continue;
        }
        let mut def = reg.texture_slots().solid(name, TextureLayout::Cube)?;
        def.opaque = opaque;
        def.translucent = translucent;
        def.break_ms = break_ms;
        reg.register(def)?;
    }
    Ok(())
}

/// 登记音符盒方块；追加在末尾且跳过已登记项，不扰动旧编号。
pub fn register_note_block(reg: &mut Registry) -> Result<(), String> {
    use mw_sandbox::signal_names::NOTE_BLOCK;
    use mw_world::{HarvestReq, ToolKind};
    if reg.lookup(NOTE_BLOCK).is_some() {
        return Ok(());
    }
    let mut def = reg.texture_slots().solid(NOTE_BLOCK, TextureLayout::Cube)?;
    def.solid = true;
    def.opaque = true;
    def.usable = true;
    def.break_ms = 800;
    def.harvest = Some(HarvestReq {
        kind: ToolKind::Axe,
        min_tier: 0,
    });
    reg.register(def)?;
    Ok(())
}

/// 依次登记活塞族方块与音符盒方块；追加在末尾且跳过已登记项，不扰动旧编号。
pub fn register_actuator_blocks(reg: &mut Registry) -> Result<(), String> {
    register_piston_blocks(reg)?;
    register_note_block(reg)
}

/// 一张方块表里的电路方块，按编号直接查。
#[derive(Clone, Debug, Default)]
pub struct Pieces {
    by_id: Vec<Option<Piece>>,
    ids: HashMap<Piece, BlockId>,
}

impl Pieces {
    /// 由按编号排列的方块全名建表。
    pub fn new<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        let known: HashMap<String, Piece> = Piece::all().map(|p| (p.name(), p)).collect();
        let mut out = Self::default();
        for (i, name) in names.into_iter().enumerate() {
            let piece = known.get(name).copied();
            if let Some(p) = piece {
                out.ids.entry(p).or_insert(BlockId(i as u32));
            }
            out.by_id.push(piece);
        }
        out
    }

    /// 由注册表建表。
    pub fn of_registry(reg: &dyn BlockRegistry) -> Self {
        Self::new((0..reg.len()).map(|i| reg.def(BlockId(i as u32)).map_or("", |d| &d.name)))
    }

    /// 编号对应的电路方块。
    pub fn get(&self, id: BlockId) -> Option<Piece> {
        self.by_id.get(id.0 as usize).copied().flatten()
    }

    /// 电路方块的编号，这张表里没有就是 `None`。
    pub fn id(&self, piece: Piece) -> Option<BlockId> {
        self.ids.get(&piece).copied()
    }
}
