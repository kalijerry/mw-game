use super::*;

fn set(values: &[u8]) -> TileSet {
    TileSet {
        size: 1,
        layers: values.iter().map(|&v| vec![v; 4]).collect(),
        surfaces: vec![],
    }
}

#[test]
fn direct_and_buffered_packing_preserve_order_and_remap_only_tiles() {
    let layers = LayerTable(vec![0, 1, 2, 1]).paged(2);
    let a = ChunkVertex {
        pos: [-3.25, 0.125, 17.],
        normal: 3,
        u: 241,
        v: 5,
        tile: 2,
        block_light: 19,
        sky_light: 227,
        ao: 2,
        flags: 7,
    };
    let b = ChunkVertex {
        tile: 3,
        block_light: 64,
        ..a
    };
    let c = ChunkVertex {
        tile: u16::MAX,
        pos: [1., 2., 3.],
        ..a
    };
    let order = [c, a, b, a];
    let second = ChunkVertex {
        tile: PAGE as u16,
        ..a
    };
    let expected = [
        ChunkVertex { tile: 0, ..c },
        second,
        ChunkVertex { tile: 1, ..b },
        second,
    ]
    .map(|v| v.to_bytes());
    assert_eq!(
        layers.pack(order.iter()).as_slice(),
        expected.as_flattened()
    );

    let mut bytes = [0xab; 4 * VERTEX_BYTES + 8];
    let end = 4 + 4 * VERTEX_BYTES;
    layers.pack_into(order.iter(), wgpu::WriteOnly::from_mut(&mut bytes[4..end]));
    layers.pack_into(
        std::iter::empty(),
        wgpu::WriteOnly::from_mut(&mut bytes[..0]),
    );
    assert_eq!(&bytes[4..end], expected.as_flattened());
    assert_eq!(bytes[..4], [0xab; 4]);
    assert_eq!(bytes[end..], [0xab; 4]);
}

#[test]
fn identical_images_share_a_layer() {
    let got = dedupe(&set(&[0, 7, 9, 7, 0]), 2048);
    assert_eq!(got.set.layers, set(&[0, 7, 9]).layers);
    let layers: Vec<u16> = (0..6).map(|s| got.table.layer(s)).collect();
    assert_eq!(layers, [0, 1, 2, 1, 0, 0]);
    assert_eq!(got.dropped, 0);
}

#[test]
fn overflowing_images_fall_back_to_the_missing_layer() {
    let got = dedupe(&set(&[0, 1, 2, 3, 1, 3]), 3);
    assert_eq!(got.set.layers.len(), 3);
    let layers: Vec<u16> = (0..6).map(|s| got.table.layer(s)).collect();
    assert_eq!(layers, [0, 1, 2, 0, 1, 0]);
    assert_eq!(got.dropped, 1);
}

#[test]
fn the_same_colours_with_another_surface_get_their_own_layer() {
    let mut two = set(&[5, 5, 5]);
    let shiny = Surface {
        map: vec![255; 4],
        ..Surface::default()
    };
    two.surfaces = vec![Surface::default(), shiny.clone()];
    let got = dedupe(&two, 2048);
    let layers: Vec<u16> = (0..3).map(|s| got.table.layer(s)).collect();
    assert_eq!(layers, [0, 1, 0]);
    assert_eq!(got.set.surfaces, [Surface::default(), shiny]);
}

#[test]
fn painted_blocks_take_their_own_numbers_past_both_pages() {
    let mut two = set(&[0, 1, 2]);
    two.layers.extend([vec![3; 64], vec![4; 64], vec![3; 64]]);
    two.surfaces = vec![Surface::default(); 3];
    let painted = Surface {
        atlas: true,
        ..Surface::default()
    };
    two.surfaces
        .extend([painted.clone(), painted.clone(), painted]);
    assert!(two.is_valid());
    assert_eq!(distinct(&two), 3);
    let got = dedupe(&two, 3);
    assert_eq!(
        (got.set.layers.len(), got.atlas.len(), got.dropped),
        (3, 2, 0)
    );
    let table = got.table.paged(2);
    let layers: Vec<usize> = (0..6).map(|s| usize::from(table.layer(s))).collect();
    assert_eq!(layers, [0, 1, PAGE, ATLAS, ATLAS + 1, ATLAS]);
}

#[test]
fn third_page_mapping_and_slice_split_cover_all_three_pages() {
    assert_eq!((PAGES, ATLAS), (3, 6144));
    let raw: Vec<u32> = (0..5).collect();
    assert_eq!(pages(&raw, 2), [&[0, 1][..], &[2, 3][..], &[4][..]]);
    assert_eq!(pages(&raw[..2], 2), [&[0, 1][..], &[][..], &[][..]]);
    let table = LayerTable(vec![
        0,
        1,
        2,
        3,
        4,
        5,
        6,
        ATLAS as u16,
        (ATLAS + 1) as u16,
    ])
    .paged(2);
    let mapped: Vec<usize> = (0..9).map(|s| usize::from(table.layer(s))).collect();
    assert_eq!(
        mapped,
        [
            0,
            1,
            PAGE,
            PAGE + 1,
            PAGE * 2,
            PAGE * 2 + 1,
            0,
            ATLAS,
            ATLAS + 1
        ]
    );
    let empty_cap = LayerTable(vec![0, 1, ATLAS as u16]).paged(0);
    assert_eq!(
        (empty_cap.layer(0), empty_cap.layer(1), empty_cap.layer(2)),
        (0, 0, ATLAS as u16)
    );
}
