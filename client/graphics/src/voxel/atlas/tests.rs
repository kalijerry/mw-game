use super::*;

/// 按给定上限另开一台设备；没有能用的就跳过。
fn small(width: u32, layers: u32) -> Option<(Device, Queue)> {
    let instance = Instance::default();
    let adapter =
        pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default())).ok()?;
    let limits = Limits {
        max_texture_dimension_2d: width,
        max_texture_array_layers: layers,
        ..Limits::default()
    };
    pollster::block_on(adapter.request_device(&DeviceDescriptor {
        required_limits: limits,
        ..Default::default()
    }))
    .ok()
}

fn blocks(count: usize, side: usize) -> Vec<Vec<u8>> {
    vec![vec![200; side * side * 4]; count]
}

#[test]
fn a_block_that_does_not_fit_shrinks_and_says_so() {
    let Some((device, queue)) = small(2048, 256) else {
        return;
    };
    let atlas = Atlas::new(&device, &queue, &blocks(3, 512));
    assert_eq!(atlas.side, 256);
    assert!(atlas.note.as_deref().unwrap().contains("256/512"));
    let whole = Atlas::new(&device, &queue, &blocks(3, 64));
    assert_eq!((whole.side, whole.note), (64, None));
}

#[test]
fn an_atlas_that_cannot_exist_is_left_out_with_a_note() {
    let Some((device, queue)) = small(2048, 1) else {
        return;
    };
    let atlas = Atlas::new(&device, &queue, &blocks(65, 64));
    assert_eq!(atlas.side, 0);
    assert!(atlas.note.unwrap().contains("装不下"));
    assert_eq!(Atlas::new(&device, &queue, &[]).note, None);
}

#[test]
fn blocks_of_different_sizes_meet_at_one_size() {
    assert_eq!(fit(&[7; 16 * 4], 8).len(), 8 * 8 * 4);
    let small = [[1, 2, 3, 4], [5, 6, 7, 8], [9, 9, 9, 9], [0, 0, 0, 0]].concat();
    assert_eq!(fit(&small, 4)[..8], [1, 2, 3, 4, 1, 2, 3, 4]);
    assert_eq!((levels(64), levels(16), levels(2)), (5, 3, 1));
}
