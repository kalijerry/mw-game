//! 核对网格队列的重排、等待与老任务推进。

use super::*;

fn young(pos: ChunkPos) -> PendingMesh {
    PendingMesh { pos, since: 0 }
}

#[test]
fn rebuilds_heap_and_pops_nearest_after_center_move() {
    let mut q = MeshQueue::new(ChunkPos::new(0, 0, 0));
    let near_old = ChunkPos::new(1, 0, 0);
    let mid = ChunkPos::new(5, 0, 0);
    let near_new = ChunkPos::new(10, 0, 0);
    q.extend([near_old, mid, near_new]);
    q.remove(&mid);
    // 移至 (9, 0, 0) 后，堆必须按新中心重建且丢弃懒删除的 mid。
    q.ensure_priority(ViewPriority::new(ChunkPos::new(9, 0, 0), [0; 3]));
    assert_eq!(q.len(), 2);
    assert_eq!(q.pop(), Some(near_new));
    assert_eq!(q.pop(), Some(near_old));
    assert_eq!(q.pop(), None);
}

#[test]
fn parked_chunks_stay_queued_and_come_back_nearest_first() {
    let at = |x| ChunkPos::new(x, 0, 0);
    let mut q = MeshQueue::new(at(0));
    q.extend([at(1), at(2), at(3)]);
    let first = q.pop_candidate().unwrap();
    q.park(first);
    assert!(q.contains(&at(1)) && q.len() == 3);
    q.insert(at(1)); // 又脏了一次，不会多出一份。
    assert_eq!(q.pop(), Some(at(2)), "接着看远一点的");
    q.recall();
    assert_eq!(
        [q.pop(), q.pop(), q.pop()],
        [Some(at(1)), Some(at(3)), None]
    );
    // 搁置期间撤掉的不再回来；换了中心时搁置的也重新排。
    q.extend([at(4), at(5)]);
    q.pop_candidate().into_iter().for_each(|p| q.park(p));
    q.remove(&at(4));
    q.recall();
    assert_eq!(q.pop(), Some(at(5)));
    q.park(young(at(5)));
    q.ensure_priority(ViewPriority::new(at(9), [0; 3]));
    assert_eq!([q.pop(), q.pop()], [Some(at(5)), None]);
}

#[test]
fn repeated_misses_skip_at_most_one_fast_update() {
    let p = ChunkPos::new(-4_000_000_000, 9, 0);
    let other = p.offset([1, 0, 0]);
    let mut q = MeshQueue::new(p);
    let t = Instant::now();
    q.end_scan(t, [p].into_iter().map(young).collect(), false);
    assert_eq!(q.len(), 1);
    assert!(q.contains(&p) && !q.is_empty());
    q.insert(other);
    q.begin_scan(t, false);
    assert_eq!(q.pop(), Some(other));
    assert_eq!(q.pop(), None);
    // 时间不推进也不能一直搁置同一批。
    q.end_scan(t, [other].into_iter().map(young).collect(), false);
    q.begin_scan(t, false);
    assert_eq!(q.pop(), Some(p));
    assert_eq!(q.pop(), None);
    q.end_scan(t, [p].into_iter().map(young).collect(), false);
    // 间隔够长时下一次就能重试，仍按距离排序。
    q.begin_scan(t + RETRY_GAP, false);
    assert_eq!([q.pop(), q.pop()], [Some(p), Some(other)]);
    assert!(q.is_empty());
}

#[test]
fn a_dirty_chunk_reenters_immediately_and_an_unloaded_one_stays_out() {
    let at = |x| ChunkPos::new(x, 0, 0);
    let mut q = MeshQueue::new(at(0));
    let t = Instant::now();
    q.end_scan(
        t,
        [at(1), at(2), at(3), at(4)]
            .into_iter()
            .map(young)
            .collect(),
        false,
    );
    q.remove(&at(1));
    q.remove(&at(2));
    q.extend([at(2), at(3), at(3)]);
    q.begin_scan(t, false);
    assert_eq!(q.len(), 3);
    assert_eq!(
        [q.pop(), q.pop(), q.pop()],
        [Some(at(2)), Some(at(3)), None]
    );
    q.ensure_priority(ViewPriority::new(at(5), [0; 3]));
    assert_eq!(q.pop(), Some(at(4)));
    q.end_scan(t, Vec::new(), false);
    assert!(q.is_empty());
    assert_eq!(q.pop(), None);
}

#[test]
fn continuing_a_scan_still_reaches_far_chunks_and_edits_wake_everyone() {
    let at = |x| ChunkPos::new(x, 0, 0);
    let mut q = MeshQueue::new(at(0));
    let t = Instant::now();
    q.insert(at(9));
    q.end_scan(t, [at(1)].into_iter().map(young).collect(), true);
    q.begin_scan(t + RETRY_GAP, false);
    assert_eq!(q.pop(), Some(at(9)));
    assert_eq!(q.pop(), None);
    q.end_scan(
        t + RETRY_GAP,
        [at(9)].into_iter().map(young).collect(),
        false,
    );
    q.begin_scan(t + RETRY_GAP, true);
    assert_eq!([q.pop(), q.pop()], [Some(at(1)), Some(at(9))]);
    assert!(q.is_empty());
}

#[test]
fn a_held_chunk_only_requeues_on_release() {
    let [a, b] = [1, 2].map(|x| ChunkPos::new(x, 0, 0));
    let mut q = MeshQueue::new(a);
    q.hold(young(a));
    q.hold(young(b));
    q.insert(b);
    q.ensure_priority(ViewPriority::new(b, [0; 3]));
    q.begin_scan(Instant::now(), true);
    assert_eq!(q.pop(), None);
    assert_eq!(q.len(), 2);
    q.remove(&a);
    q.release();
    assert_eq!(q.pop(), Some(b));
    assert!(q.is_empty());
}

#[test]
fn old_ready_work_can_overtake_new_near_work() {
    let home = ChunkPos::new(5_000_000_000, 2, 0);
    let far = home.offset([-32, 0, 0]);
    let mut q = MeshQueue::new(home);
    q.ensure_priority(ViewPriority::new(home, [12, 0, 0]));
    q.insert(far);

    let t = Instant::now();
    for _ in 0..MAX_DISTANCE_DELAY {
        q.begin_scan(t, false);
        q.insert(home);
        assert_eq!(q.pop(), Some(home));
    }

    // 转向时重建堆，保留已排队任务的等待时间。
    q.ensure_priority(ViewPriority::new(home, [-12, 0, 0]));
    q.begin_scan(t, false);
    q.insert(home);
    assert_eq!([q.pop(), q.pop(), q.pop()], [Some(far), Some(home), None]);
}
