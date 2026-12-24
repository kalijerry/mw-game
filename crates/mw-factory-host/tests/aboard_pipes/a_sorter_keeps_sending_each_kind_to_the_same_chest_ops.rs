//! 从 `aboard_pipes` 拆出：`a_sorter_keeps_sending_each_kind_to_the_same_chest`、`fluid_lines_and_tanks_keep_every_drop`、`a_line_left_half_behind_hands_its_goods_back`。

use super::*;

#[test]
fn a_sorter_keeps_sending_each_kind_to_the_same_chest() {
    let (from, ahead, side) = ([0, 0, 0], [4, 0, 0], [2, 0, -2]);
    let mut s = Site::open(&[
        (from, "chest"),
        ([1, 0, 0], "pipe_t0"),
        ([2, 0, 0], "pipe_sorter"),
        ([3, 0, 0], "pipe_t0"),
        (ahead, "chest"),
        ([2, 0, -1], "pipe_t0"),
        (side, "chest"),
    ]);
    s.put(from, "coal", 40);
    s.put(from, "stick", 40);
    // 出口按坐标排：第 0 个朝旁边，第 1 个朝前。转三个直角以后正好对调。
    let fork = s.at([2, 0, 0]);
    let industry = &mut s.state.industry;
    industry.configure(fork, "list:0:coal").unwrap();
    industry.configure(fork, "list:1:stick").unwrap();
    s.settle();
    s.run(5_000);
    assert!(s.moving() > 0 && s.has(side, "coal") > 0);
    assert_eq!((s.has(side, "stick"), s.has(ahead, "coal")), (0, 0));

    let before = s.moving();
    s.haul(DECK, 3);
    assert_eq!(s.moving(), before);
    let [from, ahead, side] = [from, ahead, side].map(|d| turned(d, 3));
    s.run(60_000);
    assert_eq!((s.has(side, "coal"), s.has(ahead, "stick")), (40, 40));
    assert_eq!((s.has(side, "stick"), s.has(ahead, "coal")), (0, 0));
    assert_eq!(s.has(from, "coal") + s.has(from, "stick") + s.moving(), 0);
}

#[test]
fn fluid_lines_and_tanks_keep_every_drop() {
    let (from, to) = ([0, 0, 0], [3, 0, 0]);
    let mut s = Site::open(&[
        (from, "tank"),
        ([1, 0, 0], "fluid_pipe_t0"),
        ([2, 0, 0], "fluid_pipe_t0"),
        (to, "tank"),
    ]);
    let at = s.at(from);
    let tank = s.state.tanks.tank_at(&s.world, at).unwrap();
    assert_eq!(tank.write().unwrap().fill(1, 3_000).unwrap(), 3_000);
    let held = |s: &mut Site, d| {
        let at = s.at(d);
        let t = s.state.tanks.tank_at(&s.world, at).unwrap();
        let n = t.read().unwrap().amount();
        n
    };
    s.settle();
    s.run(1_000);
    let mid = s.state.industry.fluid_pipes().in_transit();
    assert!(mid > 0 && held(&mut s, from) < 3_000);
    let (mut a, mut b) = (from, to);
    for (place, turn) in [(DECK, 0), (LATER, 2)] {
        s.haul(place, turn);
        (a, b) = (turned(a, turn), turned(b, turn));
        let got = held(&mut s, b);
        s.run(1_000);
        let mid = s.state.industry.fluid_pipes().in_transit();
        assert_eq!(held(&mut s, a) + mid + held(&mut s, b), 3_000);
        assert!(held(&mut s, b) > got, "转 {turn} 后没照原样流");
    }
}

#[test]
fn a_line_left_half_behind_hands_its_goods_back() {
    let (from, to) = ([0, 0, 0], [3, 0, 0]);
    let mut s = Site::open(&[
        (from, "chest"),
        ([1, 0, 0], "pipe_t0"),
        ([2, 0, 0], "pipe_t0"),
        (to, "chest"),
    ]);
    s.put(from, "coal", 60);
    s.settle();
    s.run(2_500);
    let (left, mid, got) = (s.has(from, "coal"), s.moving(), s.has(to, "coal"));
    assert!(mid > 0);
    // 只有后一节管子上了车。
    let (old, new) = (s.at([2, 0, 0]), DECK);
    let hauls = [(old, new)].map(|(from, to)| Haul { from, to, turn: 0 });
    s.state.haul(&hauls);
    let pipe = s.reg.lookup("base:pipe_t0").unwrap();
    s.world.set_block(old, AIR);
    s.world.set_annex(new, pipe);
    let event = WorldEvent::BlockChanged {
        pos: new,
        old: AIR,
        new: pipe,
    };
    let mut back = s.state.aboard_changed(&s.world, &[event], &mut s.chests);
    back.extend(s.settle());
    let back: u32 = back.iter().flat_map(|d| &d.items).map(|i| i.1).sum();
    assert_eq!(s.moving(), 0);
    assert_eq!(
        s.has(from, "coal") + s.has(to, "coal") + back,
        left + mid + got
    );
}
