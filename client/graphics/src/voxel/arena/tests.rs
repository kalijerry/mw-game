use super::*;

fn alloc_slice(pool: &mut PagePool<u32>, next_id: &mut u32, v: u32) -> Slice {
    let (page, base_vertex) = pool.alloc_with(v, |_, _| {
        let id = *next_id;
        *next_id += 1;
        id
    });
    Slice {
        page,
        base_vertex,
        vertex_count: v,
    }
}

#[test]
fn empty_pages_are_released_back_to_baseline() {
    let mut pool = PagePool::<u32>::default();
    let mut next_id = 0;
    let mut slices = Vec::new();
    // 分配跨多个标准页的大量切片，再交叉增删。
    for _ in 0..80 {
        slices.push(alloc_slice(&mut pool, &mut next_id, 65_536));
    }
    assert!(pool.live_pages() >= 5);
    for s in slices.drain(0..40) {
        pool.free(&s);
    }
    assert!(pool.live_pages() < 5, "释放前半页后存活页数应回落");
    for _ in 0..20 {
        slices.push(alloc_slice(&mut pool, &mut next_id, 65_536));
    }
    let max_slots = pool.slots.len();
    for s in slices.drain(..) {
        pool.free(&s);
    }
    assert_eq!(pool.live_pages(), 1, "全部释放后应保留 1 张备用空页");
    assert_eq!(pool.empty_pages(), 1);
    assert_eq!(pool.used(), 0);
    assert!(max_slots >= 2);
    let before = next_id;
    let reused = alloc_slice(&mut pool, &mut next_id, 65_536);
    assert_eq!(next_id, before, "再次分配应直接复用备用空页，不新建缓冲");
    pool.free(&reused);
    assert_eq!(pool.live_pages(), 1);
}

#[test]
fn freed_middle_page_slot_is_reused_without_growing_vec() {
    let mut pool = PagePool::<u32>::default();
    let mut next_id = 0;
    let p0 = alloc_slice(&mut pool, &mut next_id, MAX_PAGE);
    let p1 = alloc_slice(&mut pool, &mut next_id, MAX_PAGE);
    let p2 = alloc_slice(&mut pool, &mut next_id, MAX_PAGE);
    assert_eq!((p0.page, p1.page, p2.page), (0, 1, 2));
    // 第 1 张空页作为备用空页保留，不销毁重建。
    assert!(!pool.free(&p1));
    assert_eq!(pool.live_pages(), 3);
    let before = next_id;
    let reused = alloc_slice(&mut pool, &mut next_id, MAX_PAGE);
    assert_eq!(reused.page, 1, "应优先复用中间已空闲页槽位");
    assert_eq!(next_id, before, "复用备用空页不应触发新建页");
    assert_eq!(pool.slots.len(), 3);
    // 释放第 1 张空页保留，释放第 2、3 张空页回收。
    assert!(!pool.free(&p0));
    assert!(pool.free(&reused));
    assert!(pool.free(&p2));
    assert_eq!(pool.live_pages(), 1);
    assert_eq!(pool.slots.len(), 1);
}

/// 页的内容用数组代替，核对换大之后每段都还在原处。
#[test]
fn a_page_doubles_in_place_before_another_is_opened() {
    let mut pool = PagePool::<Vec<u32>>::default();
    let mut sizes = Vec::new();
    let mut slices = Vec::new();
    for tag in 1..=40 {
        let count = MIN_PAGE / 2 + tag * 4;
        let (page, base_vertex) = pool.alloc_with(count, |size, old| {
            sizes.push(size);
            let mut data = old.cloned().unwrap_or_default();
            data.resize(size as usize, 0);
            data
        });
        let start = base_vertex as usize;
        let slot = pool.slots[page as usize].as_mut().expect("页");
        slot.payload[start..start + count as usize].fill(tag);
        slices.push((tag, page, base_vertex, count));
    }
    for (tag, page, base, count) in slices {
        let range = base as usize..(base + count) as usize;
        assert!(pool.get(page)[range].iter().all(|&v| v == tag));
    }
    let doubling: Vec<u32> = (16..=20).map(|n| 1 << n).collect();
    assert_eq!(sizes, [&doubling[..], &doubling[..4]].concat());
    assert_eq!(pool.live_pages(), 2);
}

#[test]
fn oversized_parts_get_their_own_page() {
    let mut pool = PagePool::<u32>::default();
    let mut next_id = 0;
    alloc_slice(&mut pool, &mut next_id, 4);
    let huge = alloc_slice(&mut pool, &mut next_id, MAX_PAGE * 3);
    assert_eq!((huge.page, huge.base_vertex), (1, 0));
    assert_eq!(pool.reserved(), MIN_PAGE + MAX_PAGE * 3);
}

#[test]
fn pending_upload_survives_growth_before_the_next_write() {
    let Ok(r) = crate::Renderer::offscreen([16, 16], false) else {
        return;
    };
    let (device, queue) = (&r.screen.device, &r.screen.queue);
    let mut arena = Arena::new("test vertices", crate::voxel::quads::index_buffer(device));
    let layers = LayerTable::default();
    let mut trace = UploadTrace::default();
    assert!(arena
        .alloc_vertices(device, queue, &layers, std::iter::empty(), &mut trace)
        .is_none());
    assert_eq!(arena.pages(), 0);

    let a = ChunkVertex {
        pos: [1., 2., 3.],
        ..ChunkVertex::from_bytes(&[0; VERTEX_BYTES])
    };
    let b = ChunkVertex {
        pos: [4., 5., 6.],
        ..a
    };
    // 不手动提交第一段，扩页时必须先完成旧页写入，再复制到新页。
    let first = arena
        .alloc_vertices(
            device,
            queue,
            &layers,
            std::iter::repeat_n(&a, MIN_PAGE as usize),
            &mut trace,
        )
        .unwrap();
    let next = arena
        .alloc_vertices(device, queue, &layers, [b, a, b, b].iter(), &mut trace)
        .unwrap();
    let packed = arena.alloc(device, queue, &layers.pack([a, b, a, b].iter()));
    assert_eq!((first.page, first.base_vertex), (0, 0));
    assert_eq!((next.page, next.base_vertex), (0, MIN_PAGE));
    assert_eq!((packed.page, packed.base_vertex), (0, MIN_PAGE + 4));

    // 只读回最终顶点页中跨越旧页边界的三个四边形。
    let expected = layers.pack([a, a, a, a, b, a, b, b, a, b, a, b].iter());
    let size = expected.len() as u64;
    let read = device.create_buffer(&BufferDescriptor {
        label: None,
        size,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let start = u64::from(MIN_PAGE - 4) * VERTEX_BYTES as u64;
    encoder.copy_buffer_to_buffer(arena.pool.get(first.page), start, &read, 0, size);
    queue.submit([encoder.finish()]);
    read.slice(..)
        .map_async(MapMode::Read, |r| r.expect("读回"));
    device.poll(PollType::wait_indefinitely()).expect("等显卡");
    assert_eq!(&*read.slice(..).get_mapped_range(), expected.as_slice());
    read.unmap();
}
