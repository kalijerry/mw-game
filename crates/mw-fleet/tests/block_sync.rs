//! 大船的方块怎么到客户端手里：整船分段收全，之后只收变过的格子；分段途中改过的不会漏。
use mw_fleet::{
    BlockLog, BlockUpdate, Catalog, Fleet, Have, Heading, Playback, Room, SpaceKey, Spaces, Tune,
    VehicleFrame, VehicleView, MOST_CHANGES,
};
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Registry, AIR};

const HULL: BlockId = BlockId(1);
const PATCH: BlockId = BlockId(2);

struct Server {
    spaces: Spaces,
    key: SpaceKey,
    log: BlockLog,
    now: u64,
    revision: u64,
}

impl Server {
    /// 100×10×100 的实心船，正好十万格。
    fn new() -> Self {
        let mut spaces = Spaces::new();
        let cells: Vec<_> = (0..100_000_i64)
            .map(|i| (BlockPos::new(i / 1000, i / 100 % 10, i % 100), HULL))
            .collect();
        let key = SpaceKey(3);
        spaces.restore(key, &cells, Vec::new());
        Self {
            spaces,
            key,
            log: BlockLog::new(1),
            now: 0,
            revision: 1,
        }
    }

    fn set(&mut self, cells: &[BlockPos], block: BlockId) {
        let space = self.spaces.get_mut(self.key).unwrap();
        for &at in cells {
            space.set(at, block);
        }
        self.revision += 1;
        self.log.record(self.revision, cells.iter().copied());
    }

    /// 照客户端此刻问的回一份。
    fn answer(&mut self, client: &Playback) -> VehicleFrame {
        let ask = client.ask();
        let held = ask.known.iter().find(|k| k.0 == self.key.0);
        let partial = ask.loading.iter().find(|l| l.key == self.key.0);
        let have = match (partial, held) {
            (Some(l), _) => Have::Partial {
                base: l.base,
                after: l.after,
            },
            (None, Some(&(_, v))) => Have::At(v),
            (None, None) => Have::Nothing,
        };
        let space = self.spaces.get(self.key).unwrap();
        let blocks = self
            .log
            .update(space, have, &mut Room::default(), &|id| name(id).to_owned());
        self.now += 50;
        VehicleFrame {
            now_ms: self.now,
            vehicles: vec![VehicleView {
                key: self.key.0,
                revision: self.log.revision(),
                core: None,
                heading: Heading::North,
                driver: None,
                levers: [0.0; 3],
                pose: mw_motion::Pose {
                    at: [0.0; 3],
                    turn: mw_motion::Quat::IDENTITY,
                    velocity: [0.0; 3],
                    spin: [0.0; 3],
                },
                blocks,
                telemetry: None,
            }],
            ..VehicleFrame::default()
        }
    }
}

fn name(id: BlockId) -> &'static str {
    ["base:air", "base:stone", "base:sand"][id.0 as usize]
}

struct Client {
    fleet: Fleet,
    spaces: Spaces,
    playback: Playback,
    registry: Registry,
    catalog: Catalog,
}

impl Client {
    fn new() -> Self {
        let mut registry = Registry::new();
        for n in ["base:stone", "base:sand"] {
            registry.register(BlockDef::solid(n, 0)).unwrap();
        }
        let catalog = Catalog::read(&registry, registry.len(), |_| false);
        Self {
            fleet: Fleet::new(Tune::default()),
            spaces: Spaces::new(),
            playback: Playback::default(),
            registry,
            catalog,
        }
    }

    fn take(&mut self, frame: &VehicleFrame) {
        let registry = &self.registry;
        let find = |n: &str| registry.lookup(n);
        let playback = &mut self.playback;
        playback.take(
            &mut self.fleet,
            &mut self.spaces,
            &self.catalog,
            frame,
            &find,
        );
    }

    /// 问一次收一次；返回这次带来多少格。
    fn round(&mut self, server: &mut Server) -> usize {
        let frame = server.answer(&self.playback);
        self.take(&frame);
        let blocks = frame.vehicles[0].blocks.as_ref();
        blocks.map_or(0, |b| b.blocks().cells.len())
    }

    fn matches(&self, server: &Server) -> bool {
        let mine = self.spaces.get(server.key).map(|s| s.cells());
        mine == server.spaces.get(server.key).map(|s| s.cells())
    }
}

#[test]
fn a_hundred_thousand_cells_arrive_in_pages_and_then_only_changes_travel() {
    let (mut server, mut client) = (Server::new(), Client::new());
    let mut pages = 0;
    while client.playback.known().is_empty() {
        assert!(client.round(&mut server) > 0);
        pages += 1;
        assert!(pages < 100);
    }
    assert!(pages > 1, "一段装不下十万格");
    assert!(client.matches(&server));
    assert_eq!(client.round(&mut server), 0, "没变就不带方块");

    let hole = BlockPos::new(50, 5, 50);
    server.set(&[hole], AIR);
    let started = std::time::Instant::now();
    assert_eq!(client.round(&mut server), 1);
    println!("改一格两端合计 {:?}", started.elapsed());
    assert!(client.matches(&server));
}

#[test]
fn edits_during_the_transfer_and_lost_or_repeated_replies_still_converge() {
    let (mut server, mut client) = (Server::new(), Client::new());
    let first = server.answer(&client.playback);
    client.take(&first);
    // 已经发过的和还没发到的地方各改一处。
    let [sent, ahead] = [BlockPos::new(0, 0, 0), BlockPos::new(99, 9, 99)];
    server.set(&[sent], PATCH);
    server.set(&[ahead], AIR);
    // 丢一份回复，再把旧的一份重复送到。
    let _lost = server.answer(&client.playback);
    client.take(&first);
    for _ in 0..100 {
        client.round(&mut server);
    }
    assert!(client.matches(&server));
}

#[test]
fn falling_far_behind_refetches_the_whole_ship() {
    let (mut server, mut client) = (Server::new(), Client::new());
    while client.playback.known().is_empty() {
        client.round(&mut server);
    }
    let many: Vec<_> = (0..MOST_CHANGES as i64 + 1)
        .map(|i| BlockPos::new(i / 1000, i / 100 % 10, i % 100))
        .collect();
    server.set(&many, AIR);
    let frame = server.answer(&client.playback);
    assert!(matches!(
        frame.vehicles[0].blocks,
        Some(BlockUpdate::Page { after: None, .. })
    ));
    client.take(&frame);
    for _ in 0..100 {
        client.round(&mut server);
    }
    assert!(client.matches(&server));
}
