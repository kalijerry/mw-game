//! 权威端掉落物流体查询（静水/流动水 `base:water_flow1..7`、`drift`、`surface_y`）与材质覆盖透传测试。

use super::super::block_table::BlockTable;
use super::super::terrain::TerrainSnapshot;
use super::{fluid, ServerDropField};
use mw_coord::Coord;
use mw_mod_drops::Field;
use mw_physics::{MaterialDef, MaterialId, MaterialPairOverride, PhysicsRegistryBuilder};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, LocalPos};
use std::collections::BTreeMap;
use std::sync::Arc;

fn build_water_table() -> (Arc<BlockTable>, Vec<String>) {
    let mut names = vec![
        "base:air".to_owned(),
        "base:stone".to_owned(),
        "base:water".to_owned(),
    ];
    for level in 1..=7 {
        names.push(format!("base:water_flow{level}"));
    }
    let items = mw_sandbox::builtin().unwrap().0;
    let table = Arc::new(BlockTable::build(&names, &items).unwrap());
    (table, names)
}

fn field_from_blocks(
    table: Arc<BlockTable>,
    placements: &[(Coord, Coord, Coord, &str)],
) -> ServerDropField {
    let mut chunks = BTreeMap::new();
    for &(x, y, z, name) in placements {
        let bp = BlockPos::new(x, y, z);
        let chunk = chunks.entry(bp.chunk()).or_insert_with(Chunk::default);
        let id = table
            .id(name)
            .unwrap_or_else(|| panic!("missing block {name}"));
        chunk.set(bp.local(), id);
    }
    let field = ServerDropField::with_table(table);
    let snap = TerrainSnapshot {
        placements: 0,
        chunks,
        log: Default::default(),
    };
    field.sync(1, &snap);
    field
}

#[test]
fn recognizes_source_and_all_seven_flowing_water_levels() {
    let (table, names) = build_water_table();
    assert!(!fluid::is_wet(&table, table.id("base:air").unwrap()));
    assert!(!fluid::is_wet(&table, table.id("base:stone").unwrap()));
    assert!(fluid::is_wet(&table, table.id("base:water").unwrap()));
    for level in 1..=7 {
        let name = format!("base:water_flow{level}");
        let id = table.id(&name).unwrap();
        assert!(fluid::is_wet(&table, id), "{name} 未被识别为流体");
        assert!(fluid::is_water_name(&name), "{name} 兜底名称未识别");
    }
    assert!(!fluid::is_water_name("base:water_flow0"));
    assert!(!fluid::is_water_name("base:water_flow8"));
    assert!(!fluid::is_water_name("base:stone"));

    // 规则表未绑定时仍通过名称兜底识别流动水。
    let raw = ServerDropField::default();
    raw.set_names(names);
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(1, 2, 3), BlockId(5)); // base:water_flow3
    let mut chunks = BTreeMap::new();
    chunks.insert(ChunkPos::new(0, 0, 0), chunk);
    raw.sync(
        1,
        &TerrainSnapshot {
            placements: 0,
            chunks,
            log: Default::default(),
        },
    );
    assert!(raw.wet([1, 2, 3]));
    assert!(!raw.wet([0, 2, 3]));
}

#[test]
fn flow_uses_mw_world_drift_and_surface_y_matches_fluid_level() {
    let (table, _) = build_water_table();
    let placements = [
        (4, 2, 4, "base:stone"),
        (5, 2, 4, "base:water"),
        (6, 2, 4, "base:water_flow7"),
        (7, 2, 4, "base:water_flow6"),
        (10, 2, 4, "base:water"),
        (10, 1, 4, "base:water"),
    ];
    let field = field_from_blocks(table, &placements);

    // 源格 -> flow7 -> flow6 朝 +X 流动，速度与 mw_world::fluid::drift 一致（0.8 格/秒）。
    assert!(field.wet([6, 2, 4]));
    assert!(field.wet([7, 2, 4]));
    let f7 = field.flow([6, 2, 4]);
    assert!(
        f7[0] > 0.7 && f7[0] <= mw_world::fluid::FASTEST_DRIFT,
        "f7={f7:?}"
    );
    assert_eq!(f7[1], 0.0);

    // 独立静水格周围都是空气时，流向指向四邻空气对称抵消为零。
    let still = field.flow([10, 2, 4]);
    assert_eq!(still, [0.0, 0.0]);

    // 真实液面高度：顶层源 0.875，水下满格 1.0，流动水按 level * 0.875 / 8.0。
    assert_eq!(field.fluid_surface_y([5, 2, 4]), Some(2.875));
    assert_eq!(field.fluid_surface_y([10, 1, 4]), Some(2.0));
    let expected_f7 = 2.0 + 7.0 * 0.875 / 8.0;
    let expected_f6 = 2.0 + 6.0 * 0.875 / 8.0;
    assert_eq!(field.fluid_surface_y([6, 2, 4]), Some(expected_f7));
    assert_eq!(field.fluid_surface_y([7, 2, 4]), Some(expected_f6));
    assert_eq!(field.fluid_surface_y([4, 2, 4]), None);
}

#[test]
fn pair_overrides_pass_through_server_drop_field() {
    let field = ServerDropField::default();
    let custom_mat = MaterialId("test:rubber".to_owned());
    let drop_mat = MaterialId(mw_physics::DROP_MATERIAL_ID.to_owned());
    let custom_def = MaterialDef {
        static_friction: 0.4,
        kinetic_friction: 0.3,
        restitution: 0.65,
    };
    let mut builder = PhysicsRegistryBuilder::with_defaults();
    builder
        .register_material(custom_mat.clone(), custom_def, "test")
        .unwrap();
    builder
        .register_pair_override(MaterialPairOverride {
            pair: (drop_mat.clone(), custom_mat.clone()),
            effective: custom_def,
            source_pack: "test".to_owned(),
        })
        .unwrap();
    let frozen = Arc::new(builder.freeze().unwrap());
    field.set_physics(Arc::clone(&frozen));

    let got = field.material_overrides();
    let matched = got.iter().find(|ov| {
        (ov.pair.0 == drop_mat && ov.pair.1 == custom_mat)
            || (ov.pair.0 == custom_mat && ov.pair.1 == drop_mat)
    });
    assert_eq!(matched.map(|ov| ov.effective), Some(custom_def));
    assert_eq!(matched.map(|ov| ov.source_pack.as_str()), Some("test"));
}
