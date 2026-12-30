//! 从宿主请求入口观察高速飞行、急转、停下和传送的区块派发。

use mw_stream::{ChunkStreamer, StreamConfig};
use mw_world::{Chunk, ChunkPos, ChunkSource, FaceCullMesher, Registry};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

const HOME: ChunkPos = ChunkPos::new(5_000_000_000, 5, -5_000_000_000);
const FAST: f32 = 180.0;
const BATCH: usize = 16;

#[derive(Default)]
struct Requests(Mutex<Vec<ChunkPos>>);

impl ChunkSource for Requests {
    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!()
    }

    fn try_generate(&self, pos: ChunkPos) -> Option<Chunk> {
        self.0.lock().unwrap().push(pos);
        None
    }

    fn deferred(&self) -> bool {
        true
    }
}

fn make() -> (ChunkStreamer, Arc<Requests>) {
    let requests = Arc::new(Requests::default());
    let stream = ChunkStreamer::new(
        requests.clone(),
        Arc::new(Registry::new()),
        Arc::new(FaceCullMesher),
        StreamConfig {
            radius_h: 12,
            radius_v: 0,
            threads: 1,
            max_generating: 1,
            ..StreamConfig::default()
        },
    );
    (stream, requests)
}

fn tick(stream: &mut ChunkStreamer, requests: &Requests, center: ChunkPos) -> Vec<ChunkPos> {
    stream.update(center.origin());
    let list = std::mem::take(&mut *requests.0.lock().unwrap());
    assert!(list.len() <= BATCH, "同一帧沿用请求上限");
    list
}

fn near(center: ChunkPos) -> HashSet<ChunkPos> {
    (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| center.offset([x, 0, z])))
        .collect()
}

fn place(list: &[ChunkPos], pos: ChunkPos) -> usize {
    list.iter().position(|&p| p == pos).unwrap_or(list.len())
}

#[test]
fn straight_flight_and_turn_fill_the_near_ring_then_the_current_path() {
    let (mut stream, requests) = make();
    stream.set_motion([FAST, 0., 0.]);
    let first = tick(&mut stream, &requests, HOME);
    assert_eq!(first.first(), Some(&HOME));
    let ring = near(HOME);
    assert_eq!(
        &first[..ring.len()].iter().copied().collect::<HashSet<_>>(),
        &ring
    );

    let along = |x| HOME.offset([x, 0, 0]);
    assert!(place(&first, along(2)) < place(&first, along(3)));
    assert!(place(&first, along(3)) < place(&first, along(-2)));
    for pos in ring {
        stream.insert_remote(pos, Chunk::default());
    }

    stream.set_motion([-FAST, 0., 0.]);
    let next = tick(&mut stream, &requests, HOME);
    assert!(place(&next, along(-2)) < place(&next, along(2)));

    stream.set_motion([0.; 3]);
    let stopped = tick(&mut stream, &requests, HOME);
    assert_eq!(
        &stopped[..4],
        &[
            along(-2),
            HOME.offset([0, 0, -2]),
            HOME.offset([0, 0, 2]),
            along(2)
        ]
    );
}

#[test]
fn vertical_teleport_uses_destination_and_gaze_instead_of_old_velocity() {
    let (mut stream, requests) = make();
    stream.insert_remote(HOME, Chunk::default());
    tick(&mut stream, &requests, HOME);
    stream.set_facing([0., 1.]);
    stream.set_motion([FAST, 0., 0.]);

    let dest = HOME.offset([0, 60, 0]);
    let batch = tick(&mut stream, &requests, dest);
    assert_eq!(batch.first(), Some(&dest));
    assert!(batch.iter().all(|p| p.y == dest.y));
    assert!(place(&batch, dest.offset([0, 0, 3])) < place(&batch, dest.offset([2, 0, 0])));
}

#[test]
fn a_waiting_side_chunk_gets_a_turn_even_while_the_lead_keeps_changing() {
    let (mut stream, requests) = make();
    let waiting = HOME.offset([0, 0, 8]);
    // 两侧各留 18 个路线缺块，占满转向后的首批请求。侧面的洞等待保底。
    for pos in stream.target_chunks(HOME.origin()) {
        let route = (2..=7).contains(&pos.x.abs_diff(HOME.x)) && pos.z.abs_diff(HOME.z) <= 1;
        if !route && pos != waiting {
            stream.insert_remote(pos, Chunk::default());
        }
    }
    let requested = (0..640).any(|frame| {
        let vx = if frame % 2 == 0 { FAST } else { -FAST };
        stream.set_motion([vx, 0., 0.]);
        tick(&mut stream, &requests, HOME).contains(&waiting)
    });
    assert!(requested, "持续重排也要给仍在范围内的侧面区块补一次请求");
}

#[test]
fn staying_still_eventually_requests_every_target_without_exceeding_the_batch() {
    let (mut stream, requests) = make();
    let want: HashSet<_> = stream.target_chunks(HOME.origin()).into_iter().collect();
    let mut observed = HashSet::new();
    for _ in 0..120 {
        for pos in tick(&mut stream, &requests, HOME) {
            if observed.insert(pos) {
                stream.insert_remote(pos, Chunk::default());
            }
        }
        if observed == want {
            break;
        }
    }
    assert_eq!(observed, want);
}
