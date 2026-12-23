//! `mw-fleet` 方块目录材质密度、形状体积分数与只读动态载货质量汇总测试。
use mw_fleet::{
    aggregate_cargo_mass, cargo_delta_for_cell, shape_volume_fraction, CargoMassSource, Catalog,
};
use mw_physics::{BlockPhysicsDef, MaterialFamily, PhysicsRegistryBuilder};
use mw_vehicle::CargoMassDelta;
use mw_world::{Aabb, BlockDef, BlockRegistry, HarvestReq, Registry, Shape, StateKind, ToolKind};

fn test_registry() -> Registry {
    let mut r = Registry::new();
    let tool = |kind| Some(HarvestReq { kind, min_tier: 0 });
    for (name, harvest) in [
        ("base:iron_block", tool(ToolKind::Pickaxe)),
        ("base:copper_block", tool(ToolKind::Pickaxe)),
        ("base:stone", tool(ToolKind::Pickaxe)),
        ("base:planks", tool(ToolKind::Axe)),
        ("base:vehicle_envelope", None),
        ("base:vehicle_core", None),
    ] {
        let mut d = BlockDef::solid(name, 1);
        d.harvest = harvest;
        r.register(d).unwrap();
    }
    let mut stone_slab = BlockDef::solid("base:stone_slab", 1);
    stone_slab.harvest = tool(ToolKind::Pickaxe);
    r.register_stateful(stone_slab, StateKind::Slab).unwrap();

    let mut stone_stairs = BlockDef::solid("base:stone_stairs", 1);
    stone_stairs.harvest = tool(ToolKind::Pickaxe);
    r.register_stateful(stone_stairs, StateKind::Stairs)
        .unwrap();

    let mut flower = BlockDef::solid("base:flower", 1);
    flower.solid = false;
    flower.shape = Shape::Cross(Aabb::new([8, 0, 8], [24, 24, 24]));
    r.register(flower).unwrap();
    r
}

#[test]
fn material_mass_ordering_and_shape_volume_fractions() {
    let r = test_registry();
    let phys = PhysicsRegistryBuilder::with_defaults().freeze().unwrap();
    let cat = Catalog::read_with_physics(&r, r.len(), |_| false, Some(&phys));

    let iron = cat.cell(r.lookup("base:iron_block").unwrap()).unwrap();
    let stone = cat.cell(r.lookup("base:stone").unwrap()).unwrap();
    let planks = cat.cell(r.lookup("base:planks").unwrap()).unwrap();
    let envelope = cat
        .cell(r.lookup("base:vehicle_envelope").unwrap())
        .unwrap();

    assert!(
        iron.mass > stone.mass,
        "iron={} stone={}",
        iron.mass,
        stone.mass
    );
    assert!(
        stone.mass > planks.mass,
        "stone={} planks={}",
        stone.mass,
        planks.mass
    );
    assert!(
        planks.mass > envelope.mass,
        "planks={} envelope={}",
        planks.mass,
        envelope.mass
    );
    assert!((iron.mass - 7.80).abs() < 1e-4);
    assert!((stone.mass - 2.40).abs() < 1e-4);
    assert!((planks.mass - 0.55).abs() < 1e-4);
    assert!((envelope.mass - 0.04).abs() < 1e-4);
    assert!(iron.watertight && envelope.watertight);

    let slab = cat.cell(r.lookup("base:stone_slab").unwrap()).unwrap();
    let slab_double = cat
        .cell(r.lookup("base:stone_slab:double").unwrap())
        .unwrap();
    let stairs = cat.cell(r.lookup("base:stone_stairs").unwrap()).unwrap();
    let flower = cat.cell(r.lookup("base:flower").unwrap()).unwrap();

    assert!((slab.volume_fraction - 0.50).abs() < 1e-5);
    assert!((slab.mass - stone.mass * 0.50).abs() < 1e-4);
    assert!((slab_double.volume_fraction - 1.00).abs() < 1e-5);
    assert!((stairs.volume_fraction - 0.75).abs() < 1e-5);
    assert!(flower.volume_fraction > 0.0 && flower.volume_fraction <= 0.20);
    assert!(!flower.watertight);
    assert!((shape_volume_fraction(&Shape::Full) - 1.0).abs() < 1e-6);
}

#[test]
fn frozen_registry_override_changes_catalog_density_and_watertightness() {
    let r = test_registry();
    let mut b = PhysicsRegistryBuilder::with_defaults();
    b.with_pack_deps("hull_pack", ["base".to_owned()]);
    b.register_block_physics(
        "base:iron_block",
        BlockPhysicsDef::for_family(MaterialFamily::Metal)
            .with_volume_fraction(0.20)
            .with_watertight(true)
            .with_drag_coeff(0.85),
        "hull_pack",
    )
    .unwrap();
    let phys = b.freeze().unwrap();
    let cat = Catalog::read_with_physics(&r, r.len(), |_| false, Some(&phys));
    let plate = cat.cell(r.lookup("base:iron_block").unwrap()).unwrap();
    assert!((plate.volume_fraction - 0.20).abs() < 1e-5);
    assert!((plate.mass - 7.80 * 0.20).abs() < 1e-4);
    assert!((plate.drag_coeff - 0.85).abs() < 1e-5);
    assert!(plate.watertight);
}

struct MockCargo(Vec<CargoMassDelta>);
impl CargoMassSource for MockCargo {
    fn cargo_mass_deltas(&self) -> Vec<CargoMassDelta> {
        self.0.clone()
    }
}

#[test]
fn readonly_cargo_aggregation_filters_invalid_and_sorts_deterministically() {
    let src = MockCargo(vec![
        CargoMassDelta {
            cell: [2, 0, 1],
            mass: 3.0,
            local_offset: [0.0; 3],
        },
        CargoMassDelta {
            cell: [-1, 0, 0],
            mass: -2.0,
            local_offset: [0.0; 3],
        },
        CargoMassDelta {
            cell: [0, 0, 0],
            mass: 0.0,
            local_offset: [0.0; 3],
        },
        cargo_delta_for_cell([-3, 1, 2], 1.5, [0.1, 0.2, 0.3]).unwrap(),
    ]);
    assert!(cargo_delta_for_cell([0, 0, 0], 0.0, [0.0; 3]).is_none());
    assert!(cargo_delta_for_cell([0, 0, 0], f32::NAN, [0.0; 3]).is_none());

    let (total, sorted) = aggregate_cargo_mass(&src);
    assert!((total - 4.5).abs() < 1e-9);
    assert_eq!(sorted.len(), 2);
    assert_eq!(sorted[0].cell, [-3, 1, 2]);
    assert_eq!(sorted[1].cell, [2, 0, 1]);
}
