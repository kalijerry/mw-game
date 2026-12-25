//! Three-seed round-trip precision, reserved-flag, and chunk-seam tests for [`CompactVertex`].

use super::*;
use crate::voxel::convert::{card_rank, to_part, RawVertex};
use crate::voxel::vertex::{flags, RING_FIRST, TURNED_FIRST, VERTEX_BYTES};
use crate::voxel::world_mesh::chunk_mesh_with;
use crate::voxel::CHUNK;
use mw_world::{ChunkMesher, ChunkPos, GreedyMesher, MeshDetail};
use std::collections::BTreeMap;

use super::tests_world;

#[derive(Default)]
struct Metrics {
    verts: usize,
    non_exact_pos: usize,
    max_pos_err: f32,
    max_light_err: u8,
}

fn quant_world_key(chunk: ChunkPos, q: [u16; 3]) -> [i64; 3] {
    let step = i64::from(CHUNK) * i64::from(POS_STEPS);
    [
        chunk.x * step + i64::from(q[0]) - i64::from(POS_BIAS),
        chunk.y * step + i64::from(q[1]) - i64::from(POS_BIAS),
        chunk.z * step + i64::from(q[2]) - i64::from(POS_BIAS),
    ]
}

#[test]
fn layout_size_and_default_backend_contract() {
    assert_eq!(std::mem::size_of::<CompactVertex>(), COMPACT_VERTEX_BYTES);
    assert_eq!(std::mem::align_of::<CompactVertex>(), 4);
    assert_eq!(DefaultGeometryFormat::VERTEX_BYTES, VERTEX_BYTES);
    assert_eq!(DefaultGeometryFormat::NAME, "legacy-20b");
    const { assert!(DefaultGeometryFormat::LOSSLESS) };
    assert_eq!(CompactVertexFormat::VERTEX_BYTES, 12);
    assert_eq!(CompactVertexFormat::NAME, "compact-12b");
    const { assert!(!CompactVertexFormat::LOSSLESS) };
    const { assert!(RESERVED_FLAG_BITS >= 8) };
    assert_eq!(RESERVED_FLAG_MASK.count_ones(), RESERVED_FLAG_BITS);
    assert_eq!(POS_MIN, -8.0);
    assert_eq!(POS_MAX, 23.984_375);
}

#[test]
fn three_seed_round_trip_and_seam_consistency() {
    let (r, ids) = tests_world::registry();
    let detail = MeshDetail {
        bushy_leaves: true,
        cover: 0,
        carpet: false,
    };
    for seed in [2026u64, 9001, 424_242] {
        let (w, chunks) = tests_world::seeded_world(seed, &ids);
        let mut metrics = Metrics::default();
        let mut seam_raw: BTreeMap<[i64; 3], Vec<([f32; 3], ChunkPos)>> = BTreeMap::new();
        for pos in chunks {
            let world_mesh = GreedyMesher.mesh_detail(&w, &r, pos, detail);
            let mesh = chunk_mesh_with(&world_mesh, pos, 1, &|t| t as u16);
            for part in [&mesh.opaque, &mesh.translucent] {
                let legacy = DefaultGeometryFormat::encode_slice(&part.vertices).unwrap();
                let compact = CompactVertexFormat::encode_slice(&part.vertices).unwrap();
                assert_eq!(legacy.len(), part.vertices.len() * 20);
                assert_eq!(compact.len(), part.vertices.len() * 12);
                assert_eq!(
                    DefaultGeometryFormat::decode_slice(&legacy).unwrap(),
                    part.vertices
                );
                let decoded = CompactVertexFormat::decode_slice(&compact).unwrap();
                for (src, (dst, raw)) in part.vertices.iter().zip(
                    decoded
                        .iter()
                        .zip(compact.chunks_exact(COMPACT_VERTEX_BYTES)),
                ) {
                    let cv = CompactVertex::from_bytes(raw.try_into().unwrap());
                    let d = (0..3)
                        .map(|k| (src.pos[k] - dst.pos[k]).abs())
                        .fold(0.0f32, f32::max);
                    assert!(
                        d <= 0.5 / POS_STEPS as f32 + 1e-6,
                        "seed {seed} pos err {d}"
                    );
                    if d > 0.0 {
                        metrics.non_exact_pos += 1;
                    }
                    metrics.max_pos_err = metrics.max_pos_err.max(d);
                    assert_eq!(
                        (dst.normal, dst.u, dst.v, dst.tile, dst.ao, dst.flags),
                        (src.normal, src.u, src.v, src.tile, src.ao, src.flags)
                    );
                    let bl = dst.block_light.abs_diff(src.block_light);
                    let sl = dst.sky_light.abs_diff(src.sky_light);
                    assert!(bl <= 4 && sl <= 4, "seed {seed} light err ({bl}, {sl})");
                    metrics.max_light_err = metrics.max_light_err.max(bl.max(sl));
                    metrics.verts += 1;
                    let on_seam = src.pos[0] == 0.0
                        || src.pos[0] == 16.0
                        || src.pos[2] == 0.0
                        || src.pos[2] == 16.0;
                    if on_seam {
                        let wk = quant_world_key(pos, cv.pos_q());
                        let world_p = [
                            (pos.x * i64::from(CHUNK)) as f32 + src.pos[0],
                            src.pos[1],
                            (pos.z * i64::from(CHUNK)) as f32 + src.pos[2],
                        ];
                        seam_raw.entry(wk).or_default().push((world_p, pos));
                    }
                }
            }
        }
        let mut exact_pairs = 0usize;
        for entries in seam_raw.values() {
            let p0 = entries[0].0;
            for (p, _) in entries.iter().skip(1) {
                assert_eq!(*p, p0, "seed {seed}: distinct seam coords collided");
            }
            if entries.iter().any(|(_, c)| *c != entries[0].1) {
                exact_pairs += 1;
            }
        }
        assert!(
            metrics.verts > 500 && exact_pairs > 0,
            "seed {seed} coverage"
        );
        assert!(metrics.non_exact_pos > 0, "seed {seed} hits non-1/64 cards");
        let saved = 1.0 - (COMPACT_VERTEX_BYTES as f64 / VERTEX_BYTES as f64);
        assert!((saved - 0.4).abs() < 1e-12);
        println!(
            "seed={seed} verts={} non_exact_pos={} max_pos_err={:.6} max_light_err={} seam_pairs={} bytes_saved={:.1}%",
            metrics.verts, metrics.non_exact_pos, metrics.max_pos_err, metrics.max_light_err, exact_pairs, saved * 100.0
        );
    }
}

#[test]
fn reserved_flags_special_modes_and_errors_round_trip() {
    for reserved in 0..=u8::MAX {
        let v = ChunkVertex {
            pos: [-1.0, 17.0, 23.984_375],
            normal: RING_FIRST + 5,
            u: 127,
            v: (-127i8) as u8,
            tile: TILE_MASK,
            block_light: 255,
            sky_light: 0,
            ao: 3,
            flags: flags::CARD | flags::FINE_UV | flags::EMISSIVE | flags::INNER_LEAF,
        };
        let cv = CompactVertex::try_encode_with_flags(&v, reserved).unwrap();
        assert_eq!(CompactVertex::from_bytes(&cv.to_bytes()), cv);
        assert_eq!(cv.reserved_flags(), reserved);
        assert_eq!(cv.flags() & LEGACY_FLAG_MASK, u16::from(v.flags));
        assert_eq!(cv.decode(), v);
    }
    let raw = [RawVertex {
        pos: [0.25, 0.5, 0.75],
        face: 2,
        texture: 12,
        ao: 2,
        sky_light: 170,
        block_light: 85,
        flags: flags::CARD,
        uv: [3.25, 1.5],
    }];
    let card = to_part(&raw, &[]).vertices[0];
    let back = CompactVertex::try_encode(&card).unwrap().decode();
    assert_eq!(card_rank(&back), 3);
    assert_eq!((back.u, back.v, back.flags), (card.u, card.v, card.flags));
    assert_eq!(
        CompactVertex::try_encode(&ChunkVertex {
            normal: TURNED_FIRST + 199,
            ..card
        })
        .unwrap()
        .decode()
        .normal,
        TURNED_FIRST + 199
    );
    for v in 0..=u8::MAX {
        assert!(dequantize_light(quantize_light(v)).abs_diff(v) <= 4);
    }
    let levels: Vec<u32> = (0..=15u8).map(|k| quantize_light(k * 17)).collect();
    assert!(levels.windows(2).all(|w| w[0] < w[1]));
    let base = ChunkVertex {
        pos: [-0.4525, 4.123, 16.4525],
        ..card
    };
    let next = ChunkVertex {
        pos: [15.5475, 4.123, 0.4525],
        ..card
    };
    let (a, b) = (
        CompactVertex::try_encode(&base).unwrap(),
        CompactVertex::try_encode(&next).unwrap(),
    );
    assert_eq!(a.pos_q()[0] + 1024, b.pos_q()[0]);
    assert_eq!(a.pos_q()[2], b.pos_q()[2] + 1024);
    assert!(matches!(
        CompactVertex::try_encode(&ChunkVertex {
            pos: [f32::NAN, 0., 0.],
            ..card
        }),
        Err(CompactError::NonFinitePos { axis: 0, .. })
    ));
    assert!(matches!(
        CompactVertex::try_encode(&ChunkVertex {
            pos: [24.0, 0., 0.],
            ..card
        }),
        Err(CompactError::PosOutOfRange { axis: 0, .. })
    ));
    assert!(matches!(
        CompactVertex::try_encode(&ChunkVertex {
            tile: TILE_MASK + 1,
            ..card
        }),
        Err(CompactError::TileOutOfRange(_))
    ));
    assert!(matches!(
        CompactVertex::try_encode(&ChunkVertex { flags: 64, ..card }),
        Err(CompactError::LegacyFlagsOutOfRange(64))
    ));
    assert!(matches!(
        CompactVertexFormat::decode_slice(&[0u8; 7]),
        Err(CompactError::BadByteLength { got: 7, stride: 12 })
    ));
    assert!(matches!(
        DefaultGeometryFormat::decode_slice(&[0u8; 7]),
        Err(CompactError::BadByteLength { got: 7, stride: 20 })
    ));
}
