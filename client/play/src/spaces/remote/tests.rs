//! 服务端的清单怎么变成能走的环，以及时间怎么对。
use super::*;
use mw_forge_ring::wrap;
use mw_forge_ring::{encode_owner, pave, Forge, Owner};
use mw_space::Hold;
use mw_space_store::Spaces;
use mw_space_walk::encode_ring;
use mw_world::{BlockDef, BlockId};
use std::time::Duration;

#[test]
fn the_clock_runs_on_and_never_turns_back() {
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut clock = Clock::default();
    assert_eq!(clock.show(at(0)), 0);
    clock.sync(50_000, at(0));
    assert_eq!(clock.show(at(700)), 50_700);
    // 服务端这一秒只走了四分之三：往后也按这个快慢走，多算的四分之一秒慢慢让掉一半，不倒退。
    clock.sync(50_750, at(1000));
    let mut last = 0;
    for ms in (1000..=2000).step_by(10) {
        let now = clock.show(at(ms));
        assert!(now >= last, "{ms}");
        last = now;
    }
    // 51000 + 1000 × 0.75 − 125。
    assert_eq!(last, 51_625);
    // 差得太多（睡觉跳过了夜晚）就直接跳，快慢不变。
    assert!(clock.sync(900_000, at(2000)));
    assert_eq!(clock.show(at(2100)), 900_075);
    // 过期旧帧必须拒收，不能让旋转站倒转或跳回过去。
    assert!(!clock.sync(50_000, at(2200)));
    assert!(!clock.sync(899_999, at(2250)));
    assert_eq!(clock.show(at(2300)), 900_225);
}

#[test]
fn rings_follow_the_list() {
    let mut registry = Registry::new();
    let [a, b] = ["t:a", "t:b"].map(|n| registry.register(BlockDef::solid(n, 1)).unwrap());
    let registry = Arc::new(registry);
    let mut host = SpaceHost::remote(&registry, Arc::new(|t| t as u16)).unwrap();
    let pack = |skin: [BlockId; 3], extra: Option<BlockPos>| {
        let mut spaces = Spaces::new();
        let key = spaces.create(wrap());
        let space = spaces.get_mut(key).unwrap();
        pave(space, skin);
        if let Some(at) = extra {
            space.set(at, b);
        }
        space.pack(&*registry)
    };
    let forge = Forge {
        controller: BlockPos::new(8, 70, 58),
        facing: Facing::ALL[1],
    };
    let mut note = encode_ring(&forge.ring(), None);
    note.extend(encode_owner(Owner::new(forge.controller)));
    let mut decks = RemoteDecks {
        now_ms: 60_000,
        received: Instant::now(),
        rings: vec![(5, note)],
        forges: vec![([8, 70, 58], 1), ([0; 3], 9)],
        towers: vec![[0, 64, 0]],
    };
    let key = SpaceKey(5);

    // 方块还没到，先不放。
    host.list(&decks).unwrap();
    assert!(host.rings.is_empty());
    host.fill(key, &pack([a; 3], None)).unwrap();
    host.list(&decks).unwrap();
    assert_eq!(
        host.owners.get(&key).map(|o| o.controller),
        Some(forge.controller)
    );
    let told = host.told.as_ref().unwrap();
    assert_eq!(told.forges, [(forge.controller, forge.facing)]);
    assert_eq!(host.towers, [BlockPos::new(0, 64, 0)]);
    host.now_ms = 60_000;
    let turned = host.placed(key).unwrap();
    // 尺寸照服务端给的来：炉环比独立的大环小得多，弄错就踩不到。
    let shape = mw_ring::RingShape::legacy();
    assert_eq!(ring_shape_of(host.spaces.get(key).unwrap()), shape);
    let right = forge.ring().placed_for(shape, Time::from_ms(60_000));
    assert_eq!(turned, right.unwrap());

    // 飞着经过的人不被环留住（#2668）；步行的人真踩上才算。
    host.flying = true;
    assert!(matches!(host.nearby(60_000)[0].hold, Hold::Never));
    host.flying = false;
    let far = shape.field_leave();
    assert!(matches!(host.nearby(60_000)[0].hold, Hold::Touch { leave } if leave == far));

    // 重连后再来一份：只有不同的格子算改动。
    let on = BlockPos::new(3, 0, 3);
    host.fill(key, &pack([a; 3], Some(on))).unwrap();
    let space = host.spaces.get_mut(key).unwrap();
    assert_eq!(space.get(on), b);
    assert_eq!(space.take_changes().len(), 1);
    host.fill(key, &pack([a; 3], None)).unwrap();
    assert_eq!(host.spaces.get(key).unwrap().get(on), AIR);

    // 同一个编号换成了大环：照新的尺寸重新摆。
    let big = mw_ring::RingShape::standard();
    let wide = {
        let mut spaces = Spaces::new();
        let key = spaces.create(mw_space_store::Wrap::new(big.along(), big.around()));
        let space = spaces.get_mut(key).unwrap();
        space.set(on, b);
        space.pack(&*registry)
    };
    host.fill(key, &wide).unwrap();
    host.list(&decks).unwrap();
    assert_eq!(ring_shape_of(host.spaces.get(key).unwrap()), big);
    assert!(host.placed(key).is_some());

    // 清单里没有的环收走，同一张表里的载具不动。
    let car = SpaceKey(9);
    let cells = [(BlockPos::new(0, 0, 0), a)];
    host.spaces.restore(car, &cells, Vec::new());
    decks.rings.clear();
    decks.towers.clear();
    host.list(&decks).unwrap();
    assert!(host.rings.is_empty() && host.spaces.get(key).is_none());
    assert!(host.towers.is_empty());
    assert!(host.spaces.get(car).is_some());
    assert!(host.fill(key, b"bad").is_err());

    // 真空标记：独立环跟随清单增删，熔星炉归属环必须忽略真空标记。
    let mut vac_note = encode_ring(&forge.ring(), None);
    vac_note.extend_from_slice(RING_VACUUM_TAG.as_bytes());
    vac_note.push(b'\n');
    host.fill(key, &pack([a; 3], None)).unwrap();
    decks.rings = vec![(5, vac_note.clone())];
    host.list(&decks).unwrap();
    assert!(host.vacuum.contains(&key));
    let mut owned_vac = vac_note;
    owned_vac.extend(encode_owner(Owner::new(forge.controller)));
    decks.rings = vec![(5, owned_vac)];
    host.list(&decks).unwrap();
    assert!(!host.vacuum.contains(&key));
    decks.rings = vec![(5, encode_ring(&forge.ring(), None))];
    host.list(&decks).unwrap();
    assert!(!host.vacuum.contains(&key));
}
