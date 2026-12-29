//! Cables that do something beyond carrying power: switches, one-way valves and
//! meters. All of them are cable blocks or sit in a cable run. Drive shafts and
//! gearboxes, which carry rotation rather than power, are registered here too.

use crate::content::ContentError;
use crate::data::{BathDef, BathPartDef, CableDef, HotMachineDef, MotorDef, ToolDef};
use mw_machine::{ConverterBlock, Factory, GearAxis, GearPart, GearSide, Part};
use mw_power::convert::{Converter, LoadClass};
use mw_power::cooling::Cooler;
use mw_power::inverter::Inverter;
use mw_world::{BlockId, BlockRegistry};

#[derive(Default)]
pub(crate) struct LineParts {
    switches: Vec<BlockId>,
    pub(crate) diodes: Vec<BlockId>,
    breakers: Vec<BlockId>,
    meters: Vec<BlockId>,
    /// Each drive shaft block with the axis it lies along.
    shafts: Vec<(BlockId, u8)>,
    gearboxes: Vec<BlockId>,
    gears: Vec<(BlockId, GearPart)>,
    converters: Vec<(BlockId, ConverterBlock)>,
    motors: Vec<(BlockId, u32, u8)>,
    baths: Vec<(BlockId, bool)>,
    bath_parts: Vec<(BlockId, Part)>,
    tools: Vec<(BlockId, u8)>,
    hot: Vec<(BlockId, u8)>,
}

impl LineParts {
    /// Note what a cable entry is besides a cable.
    pub(crate) fn cable(&mut self, def: &CableDef, block: BlockId) {
        if def.switch {
            self.switches.push(block);
        }
        if def.breaker {
            self.breakers.push(block);
        }
        if def.meter {
            self.meters.push(block);
        }
    }

    /// Note the blocks that carry rotation.
    pub(crate) fn mechanical(
        &mut self,
        shafts: &[String],
        gearboxes: &[String],
        block: &dyn Fn(&str) -> Result<BlockId, ContentError>,
    ) -> Result<(), ContentError> {
        for name in shafts {
            self.shafts.push((block(name)?, 0));
            // The turned shafts, where the host registered them.
            for (axis, way) in [(1, "x"), (2, "z")] {
                if let Ok(id) = block(&format!("{name}:{way}")) {
                    self.shafts.push((id, axis));
                }
            }
        }
        for name in gearboxes {
            self.gearboxes.push(block(name)?);
        }
        Ok(())
    }

    /// 登记 `mw-machine` 提供的 21 个齿轮传动方块；只装旧方块的宿主里缺失则跳过。
    pub(crate) fn geartrain(&mut self, blocks: &dyn BlockRegistry) {
        let mut push_axial = |stem: &str, make: fn(GearAxis) -> GearPart| {
            for (suffix, axis) in [("", GearAxis::Y), (":x", GearAxis::X), (":z", GearAxis::Z)] {
                if let Some(id) = blocks.lookup(&format!("base:{stem}{suffix}")) {
                    self.gears.push((id, make(axis)));
                }
            }
        };
        push_axial("gear_shaft", GearPart::Shaft);
        push_axial("gear_small", GearPart::Small);
        push_axial("gear_large", GearPart::Large);
        let nx = GearSide::new(GearAxis::X, false);
        let px = GearSide::new(GearAxis::X, true);
        let ny = GearSide::new(GearAxis::Y, false);
        let py = GearSide::new(GearAxis::Y, true);
        let nz = GearSide::new(GearAxis::Z, false);
        let pz = GearSide::new(GearAxis::Z, true);
        let corners = [
            ("base:gear_corner", px, py),
            ("base:gear_corner_nx_ny", nx, ny),
            ("base:gear_corner_nx_py", nx, py),
            ("base:gear_corner_nx_nz", nx, nz),
            ("base:gear_corner_nx_pz", nx, pz),
            ("base:gear_corner_px_ny", px, ny),
            ("base:gear_corner_px_nz", px, nz),
            ("base:gear_corner_px_pz", px, pz),
            ("base:gear_corner_ny_nz", ny, nz),
            ("base:gear_corner_ny_pz", ny, pz),
            ("base:gear_corner_py_nz", py, nz),
            ("base:gear_corner_py_pz", py, pz),
        ];
        for (name, a, b) in corners {
            if let Some(id) = blocks.lookup(name) {
                self.gears.push((id, GearPart::Corner(a, b)));
            }
        }
    }

    /// Note a converter cabinet or harmonic filter from the data file.
    pub(crate) fn converter(&mut self, kind: &str, block: BlockId) -> Result<(), ContentError> {
        let kind = match kind {
            "rectifier_silicon" => ConverterBlock::Cabinet(Converter::RectifierSilicon),
            "rectifier_carbide" => ConverterBlock::Cabinet(Converter::RectifierCarbide),
            "drive" => ConverterBlock::Cabinet(Converter::Drive),
            "filter" => ConverterBlock::Filter,
            "cooler_air" => ConverterBlock::Cooler(Cooler::Air),
            "cooler_water" => ConverterBlock::Cooler(Cooler::Water),
            "coolant_pipe" => ConverterBlock::Pipe,
            "inverter_string" => ConverterBlock::Inverter(Inverter::String),
            "inverter_central" => ConverterBlock::Inverter(Inverter::Central),
            other => return Err(ContentError(format!("unknown converter kind {other}"))),
        };
        self.converters.push((block, kind));
        Ok(())
    }

    /// Note a machine that converter cabinets help, judged by the station it works as.
    pub(crate) fn load(&mut self, station: &str, block: BlockId) {
        const MOTORS: [&str; 6] = [
            "water_pump",
            "pump_rig",
            "mixer",
            "centrifuge",
            "air_separator",
            "crusher",
        ];
        let class = if station.starts_with("electrolyzer") {
            LoadClass::Electrolysis
        } else if MOTORS.iter().any(|m| station.starts_with(m)) {
            LoadClass::Motor
        } else {
            return;
        };
        self.converters.push((block, ConverterBlock::Load(class)));
    }

    /// Note the single-machine motors and the machines too hot for some of them.
    pub(crate) fn motors(
        &mut self,
        motors: &[MotorDef],
        hot: &[HotMachineDef],
        block: &dyn Fn(&str) -> Result<BlockId, ContentError>,
    ) -> Result<(), ContentError> {
        for m in motors {
            self.motors.push((block(&m.block)?, m.pct, m.class));
        }
        for h in hot {
            self.hot.push((block(&h.block)?, h.class));
        }
        Ok(())
    }

    /// Note the plating baths and the tanks that line up with them.
    pub(crate) fn plating(
        &mut self,
        baths: &[BathDef],
        parts: &[BathPartDef],
        block: &dyn Fn(&str) -> Result<BlockId, ContentError>,
    ) -> Result<(), ContentError> {
        for b in baths {
            self.baths.push((block(&b.block)?, b.seal));
        }
        for p in parts {
            let part = match p.part.as_str() {
                "degrease" => Part::Degrease,
                "pickle" => Part::Pickle,
                "rinse" => Part::Rinse,
                "seal" => Part::Seal,
                "hoist" => Part::Hoist,
                _ => return Err(ContentError(format!("未知的电镀线配套件 {}", p.part))),
            };
            self.bath_parts.push((block(&p.block)?, part));
        }
        Ok(())
    }

    /// Note the machine tools.
    pub(crate) fn tooling(
        &mut self,
        tools: &[ToolDef],
        block: &dyn Fn(&str) -> Result<BlockId, ContentError>,
    ) -> Result<(), ContentError> {
        for t in tools {
            let kind = match t.kind.as_str() {
                "lathe" => 0,
                "mill" => 1,
                "drill" => 2,
                "grinder" => 3,
                "furnace" => 4,
                "press" => 5,
                "heat" => 6,
                _ => return Err(ContentError(format!("未知的机床种类 {}", t.kind))),
            };
            // 只装了旧方块的宿主没有这些机床，跳过。
            if let Ok(id) = block(&t.block) {
                self.tools.push((id, kind));
            }
        }
        Ok(())
    }

    pub(crate) fn install(&self, factory: &mut Factory) {
        for &(b, kind) in &self.tools {
            factory
                .cables
                .register_machine_tool(b, kind, !matches!(kind, 0 | 4));
        }
        for &(b, seal) in &self.baths {
            factory.cables.register_bath(b, seal);
        }
        for &(b, part) in &self.bath_parts {
            factory.cables.register_bath_part(b, part);
        }
        for &b in &self.switches {
            factory.cables.register_switch(b);
        }
        for &b in &self.breakers {
            factory.cables.register_breaker(b);
        }
        for &b in &self.diodes {
            factory.cables.register_diode(b);
        }
        for &b in &self.meters {
            factory.cables.register_meter(b);
        }
        for &(b, axis) in &self.shafts {
            factory.cables.register_drive_shaft(b, axis);
        }
        for &b in &self.gearboxes {
            factory.cables.register_gearbox(b);
        }
        for &(b, part) in &self.gears {
            factory.cables.register_gear_part(b, part);
        }
        for &(b, kind) in &self.converters {
            factory.cables.register_converter(b, kind);
        }
        for &(b, pct, class) in &self.motors {
            factory.cables.register_motor_unit(b, pct, class);
        }
        for &(b, class) in &self.hot {
            factory.cables.register_hot_machine(b, class);
        }
    }
}
