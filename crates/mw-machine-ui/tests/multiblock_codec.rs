//! 多方块平行扩容、直连化工路由与副产闭环快照二进制编解码集成测试。

use mw_machine_ui::byproduct_atlas::{
    typical_byproduct_atlas, LoopStatus, ResourceKind, ResourceRef,
};
use mw_machine_ui::multiblock_codec::{
    decode_plan, encode_plan, fnv1a_32, ByproductLoopSnapshot, CodecError, DirectRoute,
    MultiblockPlanPayload, ParallelConfig, CODEC_VERSION,
};
use mw_machine_ui::multiblock_expand::{advise_expansion, ExpansionBottleneck};

fn sample_payload() -> MultiblockPlanPayload {
    let atlas = typical_byproduct_atlas();
    let acid_snap =
        ByproductLoopSnapshot::from_path(&atlas.lookup(&ResourceRef::fluid("acid_mist")));
    let slag_snap =
        ByproductLoopSnapshot::from_path(&atlas.lookup(&ResourceRef::item("mineral_slag")));
    let cinder_snap =
        ByproductLoopSnapshot::from_path(&atlas.lookup(&ResourceRef::item("inert_cinder")));

    MultiblockPlanPayload {
        parallel: ParallelConfig {
            base_parallel: 4,
            input_hatches: 2,
            energy_hatches: 1,
            hatches_per_parallel: 1,
            power_per_parallel: 160,
            energy_hatch_capacity: 320,
            shared_wall_cells: 9,
            unit_shell_cells: 26,
            target_parallel: 4,
            pipe_direct: true,
        },
        routes: vec![
            DirectRoute {
                route_id: 101,
                source_key: "acid_mist".into(),
                target_key: "weak_acid".into(),
                kind: ResourceKind::Fluid,
                fluid_direct: true,
                max_rate_ml_per_s: 1_200,
            },
            DirectRoute {
                route_id: 102,
                source_key: "mineral_slag".into(),
                target_key: "washed_ore".into(),
                kind: ResourceKind::Item,
                fluid_direct: false,
                max_rate_ml_per_s: 0,
            },
        ],
        byproducts: vec![acid_snap, slag_snap, cinder_snap],
    }
}

fn resign_checksum(bytes: &mut [u8]) {
    let split = bytes.len() - 4;
    let sum = fnv1a_32(&bytes[..split]);
    bytes[split..].copy_from_slice(&sum.to_le_bytes());
}

#[test]
fn roundtrip_is_exact_and_deterministic() {
    let payload = sample_payload();
    let first = encode_plan(&payload).expect("valid payload should encode");
    let second = encode_plan(&payload).expect("encoding should be deterministic");
    assert_eq!(first, second);

    let decoded = decode_plan(&first).expect("valid bytes should decode");
    assert_eq!(decoded, payload);

    let advice = advise_expansion(&decoded.parallel.to_expansion_spec("多方块化工反应塔"));
    assert_eq!(advice.current_parallel, 2);
    assert_eq!(advice.add_input_hatches, 2);
    assert_eq!(advice.add_energy_hatches, 1);
    assert_eq!(advice.bottleneck, ExpansionBottleneck::Both);
    assert!(advice.pipe_direct);
}

#[test]
fn empty_routes_and_byproducts_roundtrip() {
    let payload = MultiblockPlanPayload {
        parallel: ParallelConfig {
            base_parallel: 1,
            input_hatches: 1,
            energy_hatches: 1,
            hatches_per_parallel: 1,
            power_per_parallel: 0,
            energy_hatch_capacity: 0,
            shared_wall_cells: 0,
            unit_shell_cells: 18,
            target_parallel: 1,
            pipe_direct: false,
        },
        routes: vec![],
        byproducts: vec![],
    };
    let encoded = encode_plan(&payload).expect("minimal payload should encode");
    let decoded = decode_plan(&encoded).expect("minimal bytes should decode");
    assert_eq!(decoded, payload);
}

#[test]
fn rejects_corrupted_checksum_and_bad_headers() {
    let mut bytes = encode_plan(&sample_payload()).expect("valid payload should encode");
    bytes[6] ^= 0xFF;
    assert!(matches!(
        decode_plan(&bytes),
        Err(CodecError::ChecksumMismatch { .. })
    ));

    let mut bad_magic = encode_plan(&sample_payload()).expect("valid payload should encode");
    bad_magic[0] = b'X';
    resign_checksum(&mut bad_magic);
    assert_eq!(decode_plan(&bad_magic), Err(CodecError::BadMagic));

    let mut bad_ver = encode_plan(&sample_payload()).expect("valid payload should encode");
    bad_ver[4] = CODEC_VERSION + 1;
    resign_checksum(&mut bad_ver);
    assert_eq!(
        decode_plan(&bad_ver),
        Err(CodecError::UnsupportedVersion(CODEC_VERSION + 1))
    );
}

#[test]
fn rejects_truncated_and_trailing_bytes() {
    let bytes = encode_plan(&sample_payload()).expect("valid payload should encode");
    assert_eq!(decode_plan(&bytes[..4]), Err(CodecError::Truncated));

    let mut trailing = bytes.clone();
    trailing.insert(trailing.len() - 4, 0x00);
    resign_checksum(&mut trailing);
    assert_eq!(decode_plan(&trailing), Err(CodecError::TrailingBytes(1)));
}

#[test]
fn rejects_semantic_and_enum_violations() {
    let mut bad_route = sample_payload();
    bad_route.routes[0].max_rate_ml_per_s = 0;
    assert_eq!(
        encode_plan(&bad_route),
        Err(CodecError::InvalidField("max_rate_ml_per_s"))
    );

    let mut bad_wall = sample_payload();
    bad_wall.parallel.shared_wall_cells = bad_wall.parallel.unit_shell_cells + 1;
    assert_eq!(
        encode_plan(&bad_wall),
        Err(CodecError::InvalidField("shared_wall_cells"))
    );

    let mut bad_loop = sample_payload();
    bad_loop.byproducts[0].status = LoopStatus::ClosedLoop;
    bad_loop.byproducts[0].cycle_node_count = 0;
    assert_eq!(
        encode_plan(&bad_loop),
        Err(CodecError::InvalidField("cycle_node_count"))
    );

    let mut bad_dead_end = sample_payload();
    bad_dead_end.byproducts[2].status = LoopStatus::DeadEnd;
    bad_dead_end.byproducts[2].blocks_line = false;
    assert_eq!(
        encode_plan(&bad_dead_end),
        Err(CodecError::InvalidField("blocks_line"))
    );
}
