//! 离原点很远的地方，走小步、贴墙和停在方块边上都和原点一样判。
use super::*;
use crate::authority::TerrainModule;
use crate::dimension::DimScope;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_world::{coord, BlockId, Chunk, ChunkPos, Coord, LocalPos, NameTable, CHUNK_SIZE, WIDE};
use std::sync::Arc;

// 同一套场景分别放在原点和正负两头的远处，对区块原点取相对坐标后结果要一样。
mod build;
mod evict;
mod join;
mod pickup;
mod publish;
mod ride;
mod rig;

const TICKET: [u8; 32] = [37; 32];
const ME: PlayerId = PlayerId(1);

/// 区块坐标：原点和两头的远处。32 位时格子坐标到不了一千亿。
fn places() -> [Coord; 3] {
    let blocks = if WIDE { 99_900_000_000_i64 } else { 2_000_000 };
    let far = (blocks / i64::from(CHUNK_SIZE)) as Coord;
    [coord(0), far, -far]
}

/// 在区块 `(at, 0, -at)` 里铺一层地面，`x = 3` 是一堵墙，人从 `(1.5, 1, 1.5)` 起每 50 毫秒
/// 朝墙走 3 厘米。返回每一步被承认的位置（相对区块原点）和有没有被改过。
fn walk(at: Coord) -> Result<Vec<([f64; 3], u32)>> {
    let mut chunk = Chunk::default();
    for z in 0..16 {
        for x in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), BlockId(1));
        }
        for y in 1..4 {
            chunk.set(LocalPos::new(3, y, z), BlockId(1));
        }
    }
    let names = ["base:air", "base:stone"].map(String::from).to_vec();
    let names = Arc::new(NameTable::from_names(names));
    let home = ChunkPos::new(at, 0, -at);
    let mut modules = ModuleSet::new();
    let chunks = [(home, chunk)].into();
    modules.add(TerrainModule::new((*names).clone(), chunks));
    let mut st = AuthorityState::for_test(
        modules.build(WorldConfig::default()).unwrap(),
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.grants.grant(hash_ticket(&TICKET), ME, 1, home)?;
    let corner = home.origin();
    let corner = [corner.x as f64, 0., corner.z as f64];
    let world = |x: f64| mw_wire::wire_feet([corner[0] + x, 1., corner[2] + 1.5]);
    let here = |p: [f64; 3]| std::array::from_fn(|i| p[i] - corner[i]);
    // 开服找落点只看原点附近，这里直接放过去。
    st.stand_for_test(ME, world(1.5));
    let entry = st.presence.0.get_mut(&ME).unwrap();
    entry.digest = hash_ticket(&TICKET);
    let lease = entry.lease;
    let mut seen = Vec::new();
    for sequence in 1..=60 {
        let next = st.world.now_ms() + 50;
        while st.world.now_ms() < next {
            st.step_world()?;
        }
        let path = PlayerPath {
            lease,
            turn: 0,
            unsettled: false,
            steps: vec![mw_wire::PathStep {
                sequence,
                age_ms: 0,
                pose: PlayerPose {
                    feet: world(1.5 + 0.03 * sequence as f64),
                    ..Default::default()
                },
            }],
        };
        // 走一遍编解码，和真的联机一样。
        let path = PlayerPath::open(&path.seal().unwrap()).unwrap();
        let reply = st.follow_path(&TICKET, &DimScope::main(), &path)?;
        let reply = Presence::open(&reply.seal().unwrap()).unwrap();
        seen.push((here(reply.pose.feet), reply.turn));
    }
    Ok(seen)
}

#[test]
fn small_steps_and_walls_work_the_same_at_the_edge_of_the_world() -> Result<()> {
    let [near, east, west] = places().map(walk);
    let near = near?;
    let (last, turn) = near.last().unwrap();
    assert_eq!(*turn, 1, "撞墙会被改一次");
    assert!((2.65..=2.71).contains(&last[0]), "停在墙前：{last:?}");
    let moved = near.windows(2).filter(|w| w[1].0[0] > w[0].0[0]).count();
    assert!(moved >= 38, "一厘米级的步子每步都算数：{moved}");
    for far in [east?, west?] {
        for (n, (a, b)) in near.iter().zip(&far).enumerate() {
            assert_eq!(a.1, b.1, "第 {n} 步");
            // 两处各自取整到 1/65536 格。
            let off = (0..3).map(|i| (a.0[i] - b.0[i]).abs()).fold(0., f64::max);
            assert!(off <= 2. / 65_536., "第 {n} 步 {a:?} {b:?}");
        }
    }
    Ok(())
}
