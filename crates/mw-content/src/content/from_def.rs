//! 从 `content` 拆出：`from_def`、`install`、`recipes_for`。

use super::*;

impl Content {
    pub(crate) fn from_def(
        d: Tier1,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
        fluid_base: u32,
    ) -> Result<Self, ContentError> {
        let block = |name: &str| {
            blocks
                .lookup(name)
                .ok_or_else(|| ContentError(format!("unknown block {name}")))
        };
        let item = |key: &str| {
            items
                .id(key)
                .map(|i| i.0)
                .ok_or_else(|| ContentError(format!("unknown item {key}")))
        };
        let fluids = crate::fluids::keys()?;
        let mut out = Content {
            cables: vec![],
            generators: vec![],
            transformers: vec![],
            lines: Default::default(),
            bus: vec![],
            liquids: vec![],
            races: vec![],
            drought: None,
            heat_sources: vec![],
            vents: vec![],
            manual: vec![],
            fluid_generators: vec![],
            shaft_engines: vec![],
            storages: vec![],
            machines: vec![],
            warmups: vec![],
            flushes: vec![],
            standoffs: vec![],
            heat_links: vec![],
            labs: Default::default(),
            bulks: vec![],
            world_inputs: vec![],
            controlled: vec![],
            outfalls: vec![],
            recipes: BTreeMap::new(),
            fluids,
            skipped: vec![],
            unmade: vec![],
        };
        let fluid = |key: &str| crate::fluids::id_in(fluids, key);
        for c in &d.cables {
            let kind = CableKind {
                rated_tier: c.tier,
                capacity: c.capacity,
            };
            out.cables.push((block(&c.block)?, kind));
            out.lines.cable(c, block(&c.block)?);
        }
        for name in &d.diodes {
            out.lines.diodes.push(block(name)?);
        }
        out.lines.mechanical(&d.shafts, &d.gearboxes, &block)?;
        out.lines.motors(&d.motors, &d.hot_machines, &block)?;
        out.lines.plating(&d.baths, &d.bath_parts, &block)?;
        out.lines.tooling(&d.tools, &block)?;
        for g in &d.generators {
            let fuel = match &g.fuel {
                None => None,
                Some(f) => {
                    let mut values = Vec::new();
                    for (key, units) in &f.items {
                        values.push((item(key)?, units * MILLI));
                    }
                    Some(FuelSpec {
                        tank: f.tank_units * MILLI,
                        values,
                    })
                }
            };
            let kind = GeneratorKind {
                tier: g.tier,
                width: g.width,
                max_output: g.max_output,
                priority: g.priority,
                fuel,
                free: crate::content_fluid_gen::free_model(g.free.as_deref())?,
            };
            if let Some(n) = g.turn_units {
                out.manual.push((block(&g.block)?, n * MILLI));
            }
            out.generators.push((block(&g.block)?, kind));
        }
        out.add_fluid_generators(&d.fluid_generators, &block, &fluid)?;
        out.heat_sources = d
            .heat_sources
            .iter()
            .map(|n| block(n))
            .collect::<Result<_, _>>()?;
        out.liquids = d
            .liquids
            .iter()
            .map(|n| block(n))
            .collect::<Result<_, _>>()?;
        for (list, kind) in [
            (&d.earth_races, mw_machine::RaceBlock::Earth),
            (&d.lined_races, mw_machine::RaceBlock::Lined),
            (&d.reservoirs, mw_machine::RaceBlock::Pond),
        ] {
            for name in list {
                out.races.push((block(name)?, kind));
            }
        }
        out.drought = d.drought.map(|r| mw_machine::Drought {
            after_ms: r.after_minutes * 60_000,
            pond_ms: r.pond_minutes * 60_000,
            max_ponds: r.max_ponds,
            percent: r.percent,
        });
        for t in &d.transformers {
            out.transformers.push((block(&t.block)?, t.high_tier));
        }
        out.add_bus(&d.bus, &block)?;
        for c in &d.converters {
            out.lines.converter(&c.kind, block(&c.block)?)?;
        }
        for s in &d.storages {
            let charge = match s.charge.as_str() {
                "free_only" => ChargeMode::FreeOnly,
                "any" => ChargeMode::Any,
                other => return err(format!("unknown charge mode {other}")),
            };
            let kind = StorageKind {
                tier: s.tier,
                width: s.width,
                capacity: s.capacity_units * MILLI,
                leak: s.leak,
                charge,
                priority: s.priority,
            };
            out.storages.push((block(&s.block)?, kind));
        }
        for m in &d.machines {
            let id = block(&m.block)?;
            let kind = MachineKind {
                tier: m.tier,
                slots: m.slots,
                width: m.width,
                input_cap: m.input_cap,
                output_cap: m.output_cap,
                tanks_in: m.tanks_in.clone(),
                tanks_out: m.tanks_out.clone(),
            };
            out.machines.push((id, kind));
            out.record_machine_traits(id, m)?;
            out.lines.load(&m.station, id);
            let mut flush = std::collections::BTreeMap::new();
            let mut standoff = mw_machine::Standoff::default();
            let mut heat = std::collections::BTreeSet::new();
            let mut list = machine_recipes(recipes, &m.station, m.tier)?;
            for extra in &m.also {
                list.extend(machine_recipes(recipes, extra, m.tier)?);
            }
            for (n, r) in d.fluid_recipes.iter().enumerate() {
                // 并行控制器顶几种工位（`also`），那几种的带流体配方也要接。
                let here = r.station == m.station || m.also.contains(&r.station);
                if !here
                    || m.tier < r.min_tier
                    || !crate::content_unmade::known(r, items, &mut out.unmade)
                {
                    continue;
                }
                if r.time_ms == 0 || u64::from(r.energy) * MILLI % u64::from(r.time_ms) != 0 {
                    return err(format!("fluid recipe {}: energy is not whole power", r.key));
                }
                let side = |v: &[(String, u32)]| -> Result<Vec<(u32, u32)>, ContentError> {
                    v.iter().map(|(k, ml)| Ok((fluid(k)?, *ml))).collect()
                };
                if r.flush_ms > 0 {
                    flush.insert(fluid_base + n as u32, u64::from(r.flush_ms));
                }
                standoff.note(fluid_base + n as u32, r.standoff, r.steady);
                if r.key.starts_with("shardm_lab_") {
                    out.labs.insert((r.key.clone(), fluid_base + n as u32));
                }
                if r.heat_linked {
                    heat.insert(fluid_base + n as u32);
                }
                list.push(Recipe {
                    id: fluid_base + n as u32,
                    min_tier: m.tier,
                    inputs: r
                        .items
                        .iter()
                        .map(|(k, n)| Ok((item(k)?, *n)))
                        .collect::<Result<_, ContentError>>()?,
                    outputs: r
                        .item_outputs
                        .iter()
                        .map(|(k, n)| Ok((item(k)?, *n)))
                        .collect::<Result<_, ContentError>>()?,
                    fluids: FluidIo {
                        inputs: side(&r.inputs)?,
                        outputs: side(&r.outputs)?,
                        source: r.source,
                    },
                    modes: vec![Mode {
                        duration_ms: u64::from(r.time_ms),
                        power: u64::from(r.energy) * MILLI / u64::from(r.time_ms),
                    }],
                });
            }
            if !flush.is_empty() {
                out.flushes.push((id, flush));
            }
            if standoff != Default::default() {
                out.standoffs.push((id, standoff));
            }
            if !heat.is_empty() {
                out.heat_links.push((id, heat));
            }
            out.recipes.insert(id, list);
        }
        Ok(out)
    }

    /// Register every block kind. Call once on a fresh factory.
    pub fn install(&self, factory: &mut Factory) {
        self.cables
            .iter()
            .for_each(|&(b, k)| factory.cables.register(b, k));
        self.lines.install(factory);
        self.machines
            .iter()
            .for_each(|(b, k)| factory.machines.register(*b, k.clone()));
        self.install_machine_traits(factory);
        self.install_site_blocks(factory);
        for (b, k) in &self.generators {
            factory.power.register_generator(*b, k.clone());
        }
        self.storages
            .iter()
            .for_each(|&(b, k)| factory.power.register_storage(b, k));
    }

    /// 这种机器方块换产要清洗的配方（配方号到清洗毫秒数）；不用洗的为 `None`。
    pub fn flush_for(&self, block: BlockId) -> Option<&std::collections::BTreeMap<u32, u64>> {
        self.flushes
            .iter()
            .find(|(b, _)| *b == block)
            .map(|(_, f)| f)
    }

    /// Recipes the machine block can run, in table order.
    pub fn recipes_for(&self, block: BlockId) -> &[Recipe] {
        self.recipes.get(&block).map_or(&[], |v| v.as_slice())
    }
}
