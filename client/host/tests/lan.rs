//! 对局域网开放的验收：两个客户端经网络同时进，重名进不来，重进拿回背包和位置，关掉就进不来。
use mw_local_host::{HostConfig, LanOptions};
use mw_net::{
    negotiate_server_packs, server_fingerprint, sign_in, AuthError, Kind, Mode, NetSession,
    PackRequirements, PlayerPose, RemoteChunkSource, RemoteConfig, Request, SessionCmd,
    SessionEvent, SignInError, Trust, ENGINE_VERSION,
};
use mw_world::Coord;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

#[allow(dead_code)] // 这里只用到场地的一部分。
mod yard;
use yard::{new_world, Yard};

fn login(addr: SocketAddr, name: &str, password: &str) -> Result<RemoteConfig, SignInError> {
    let pin = server_fingerprint(addr, Mode::Auto)?;
    let request = Request {
        kind: Kind::Login,
        name,
        password,
        invite: "",
    };
    let ticket = sign_in(addr, Mode::Auto, &pin, &request)?;
    Ok(RemoteConfig {
        addr,
        trust: Trust::Pinned(pin),
        ticket,
        mode: Mode::Auto,
        expected_packs: PackRequirements::empty(ENGINE_VERSION),
        appearance_pack: None,
    })
}

/// 一个经网络进来的客人。
struct Guest {
    session: NetSession,
    feet: [f64; 3],
    inventory: Vec<u8>,
    others: usize,
    drop: Option<u64>,
}

impl Guest {
    fn join(yard: &mut Yard, addr: SocketAddr, name: &str) -> Self {
        let mut cfg = login(addr, name, "").unwrap();
        cfg.expected_packs = negotiate_server_packs(&cfg, None).unwrap().1;
        let (source, wanted) = RemoteChunkSource::pair();
        let session = NetSession::connect_with_source(cfg, yard.blocks(), source, wanted);
        let mut guest = Self {
            session,
            feet: [f64::NAN; 3],
            inventory: Vec::new(),
            others: 0,
            drop: None,
        };
        guest.until(yard, "出生", |g| !g.feet[0].is_nan());
        guest.session.set_pose(Some(PlayerPose {
            feet: guest.feet,
            ..Default::default()
        }));
        let at = guest.feet.map(|v| v.floor() as Coord);
        let chunk = mw_world::BlockPos::new(at[0], at[1], at[2]).chunk();
        guest.session.set_loaded_chunks(vec![chunk]);
        guest
    }

    fn pump(&mut self) {
        for event in self.session.poll_events() {
            match event {
                SessionEvent::Spawn { feet } => self.feet = feet,
                SessionEvent::Inventory { data, .. } => self.inventory = data,
                SessionEvent::Presence { players, .. } => self.others = players.len(),
                SessionEvent::ChunkUpdated { drops, .. } => {
                    self.drop = drops.first().map(|d| d.id).or(self.drop);
                }
                _ => {}
            }
        }
    }

    fn until(&mut self, yard: &mut Yard, what: &str, done: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < Duration::from_secs(30), "没等到{what}");
            self.pump();
            yard.pump();
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn options(dir: &std::path::Path, password: &str) -> LanOptions {
    LanOptions {
        name: "房主".into(),
        password: password.into(),
        port: 0,
        identity_dir: dir.join("identity"),
        world: "test".into(),
        build: String::new(),
        announce: false,
    }
}

#[test]
fn guests_join_by_name_and_keep_their_things() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    let mut yard = Yard::open(HostConfig::new(&dir));
    assert_eq!(yard.host.lan_port(), None);
    let port = yard.host.open_lan(&options(tmp.path(), "")).unwrap();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    let mut lin = Guest::join(&mut yard, addr, "林间");
    let mut xi = Guest::join(&mut yard, addr, "小溪");
    lin.until(&mut yard, "另外两个人", |g| g.others == 2);
    let mut names = yard.host.lan_players();
    names.sort();
    assert_eq!(names, ["小溪", "林间"]);

    let taken = SignInError::Rejected(AuthError::NameTaken);
    assert_eq!(login(addr, "林间", "").unwrap_err(), taken);
    assert_eq!(login(addr, "房主", "").unwrap_err(), taken);

    // 挖掉脚下的地，掉出来的东西进自己的背包。
    let empty = lin.inventory.clone();
    let [x, y, z] = lin.feet.map(|v| v.floor() as Coord);
    lin.session
        .send(SessionCmd::BreakBlock { pos: [x, y - 1, z] });
    lin.until(&mut yard, "掉落物", |g| g.drop.is_some());
    // 刚掉出来的要过一会儿才能捡。
    let start = Instant::now();
    while lin.inventory == empty {
        assert!(start.elapsed() < Duration::from_secs(30), "没等到捡到东西");
        let drop_id = lin.drop.unwrap();
        lin.session.send(SessionCmd::Pickup { drop_id });
        std::thread::sleep(Duration::from_millis(500));
        lin.pump();
        yard.pump();
    }
    let stood = lin.feet;
    let carried = lin.inventory.clone();
    xi.pump();
    assert_ne!(xi.inventory, carried, "两个人的背包应当分开");

    lin.session.close();
    // 在线名单过一会儿才去掉离开的人。
    let start = Instant::now();
    while yard.host.lan_players().len() > 1 {
        assert!(
            start.elapsed() < Duration::from_secs(40),
            "离开的人一直在名单里"
        );
        yard.pump();
        xi.pump();
        std::thread::sleep(Duration::from_millis(100));
    }
    let mut again = Guest::join(&mut yard, addr, "林间");
    again.until(&mut yard, "背包", |g| !g.inventory.is_empty());
    assert_eq!(again.inventory, carried);
    assert!((again.feet[0] - stood[0]).abs() < 1.0 && (again.feet[2] - stood[2]).abs() < 1.0);

    // 关掉开放后进不来，房主照常玩。
    yard.host.close_lan();
    assert_eq!(yard.host.lan_port(), None);
    assert!(matches!(
        login(addr, "新人", ""),
        Err(SignInError::Unreachable(_))
    ));
    yard.put("base:stone");
    yard.see("base:stone");
    again.session.close();
    xi.session.close();
    assert_eq!(yard.close(), []);
}

#[test]
fn a_password_is_only_needed_when_the_host_sets_one() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    let mut yard = Yard::open(HostConfig::new(&dir));
    let port = yard
        .host
        .open_lan(&options(tmp.path(), "open-sesame"))
        .unwrap();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let wrong = SignInError::Rejected(AuthError::Credentials);
    assert_eq!(login(addr, "林间", "").unwrap_err(), wrong);
    assert!(login(addr, "林间", "open-sesame").is_ok());
    assert_eq!(yard.close(), []);
}
