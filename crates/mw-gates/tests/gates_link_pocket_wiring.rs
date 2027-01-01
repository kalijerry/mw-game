//! `mw-gates` 的门址、通行检查、链路状态机、试验地块与编解码接线集成测试。

use mw_gates::*;

fn put_u32(buf: &mut [u8], off: usize, val: u32) {
    buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

fn put_u64(buf: &mut [u8], off: usize, val: u64) {
    buf[off..off + 8].copy_from_slice(&val.to_le_bytes());
}

#[test]
fn address_access_and_link_wiring() {
    let seed = i64::MIN + 42_019;
    let addr_a = allocate_address(seed, 0);
    let addr_b = allocate_address(seed, 1);
    assert_ne!(addr_a, addr_b);

    let parsed_a = parse_address(&address_text(addr_a).to_ascii_lowercase()).unwrap();
    let parsed_b = parse_address(&address_text(addr_b)).unwrap();
    assert_eq!((parsed_a, parsed_b), (addr_a, addr_b));

    let mut book = AddressBook::new(2);
    assert_eq!(
        book.add(Address(1u64 << 40), "越界"),
        Err(BookError::InvalidAddress)
    );
    book.add(parsed_a, "前哨").unwrap();
    book.add(parsed_b, "中枢").unwrap();
    assert_eq!(
        AddressBook::decode(&book.encode()).unwrap().entries(),
        &[(addr_a, "前哨".to_owned()), (addr_b, "中枢".to_owned())]
    );

    // 移除后即使地址仍有效，拨号也应被地址簿拦截。
    assert!(book.remove(addr_a));
    let rules = Rules::default();
    let mut energy = 10_000;
    assert_eq!(
        dial(&rules, &mut energy, &book, addr_a, 1, 100),
        Err(DialError::UnknownAddress)
    );
    assert_eq!(energy, 10_000);

    // 通过通行与燃料检查后重新登记并建链。
    assert_eq!(check_clearance(3, Clearance(3)), Ok(()));
    assert_eq!(
        check_clearance(2, Clearance(3)),
        Err(AccessError::InsufficientClearance { need: 3 })
    );
    let cargo_fuel = flight_fuel(3, 150);
    let return_fuel = flight_fuel(3, 0);
    assert_eq!(
        fuel_check(cargo_fuel + return_fuel, cargo_fuel, return_fuel),
        FuelCheck::Enough
    );
    assert_eq!(landing(7, &[3, 9], Some(9)), 9);
    assert_eq!(landing(7, &[3, 9], Some(5)), 7);
    let stopped = Launcher {
        period_ms: 0,
        capacity: 200,
    };
    assert_eq!(launch(&stopped, 0, 100, 1), None);
    assert_eq!(launch(&Launcher::default(), u64::MAX - 1, 100, 1), None);

    book.add(parsed_a, "前哨复建").unwrap();
    let mut link = dial(&rules, &mut energy, &book, addr_a, 1, 1_000).unwrap();
    assert_eq!((link.target(), energy), (addr_a, 7_000));
    let mut ends = Ends {
        sender_stock: 50,
        in_transit: 0,
        receiver_stock: u64::MAX - 25,
        receiver_free: 100,
    };
    link.advance_to(&rules, &mut energy, &mut ends, 6_000);
    assert_eq!(
        (link.phase(), ends.in_transit, ends.sender_stock),
        (LinkPhase::Open, 20, 30)
    );
    // receiver_stock 接近 u64::MAX，剩余空间被截断；关闭链路退回在途货物并允许重拨。
    link.advance_to(&rules, &mut energy, &mut ends, 8_000);
    assert_eq!(
        (
            ends.receiver_stock,
            ends.receiver_free,
            ends.in_transit,
            ends.sender_stock
        ),
        (u64::MAX - 5, 80, 20, 10)
    );
    link.close(&mut ends).unwrap();
    assert_eq!(
        (link.phase(), ends.sender_stock, ends.in_transit),
        (LinkPhase::Closed, 30, 0)
    );
    link.redial(&rules, &mut energy, &book, addr_b, 0, 9_000)
        .unwrap();
    assert_eq!((link.phase(), link.target()), (LinkPhase::Dialing, addr_b));
}

#[test]
fn link_ends_and_book_codec_reject_invalid_payloads() {
    let mut book = AddressBook::new(2);
    let addr = allocate_address(99, 7);
    book.add(addr, "东门").unwrap();
    let good_book = book.encode();

    // 版本号错误与尾部多余字节。
    let mut bad = good_book.clone();
    bad[0] = 2;
    assert!(AddressBook::decode(&bad).is_err());
    let mut bad = good_book.clone();
    bad.push(0xAA);
    assert!(AddressBook::decode(&bad).is_err());

    // 声明数量大于容量。
    let mut bad = good_book.clone();
    put_u32(&mut bad, 5, 3);
    assert!(AddressBook::decode(&bad).is_err());

    // 双条目重复地址与越界地址。
    book.add(allocate_address(99, 8), "西门").unwrap();
    let two_book = book.encode();
    let mut dup_book = two_book.clone();
    let second_addr_off = 1 + 4 + 4 + 8 + 8 + "东门".len();
    put_u64(&mut dup_book, second_addr_off, addr.0);
    assert!(AddressBook::decode(&dup_book).is_err());
    let mut wide_book = two_book;
    put_u64(&mut wide_book, second_addr_off, 1u64 << 40);
    assert!(AddressBook::decode(&wide_book).is_err());

    // 构造合法的拨号、开启、关闭态 Link 并验证坏数据拒收。
    let rules = Rules::default();
    let mut energy = 5_000;
    let dialing = dial(&rules, &mut energy, &book, addr, 0, 1_000).unwrap();
    let mut open = dialing.clone();
    let mut ends = Ends {
        sender_stock: 100,
        receiver_free: 100,
        ..Default::default()
    };
    open.advance_to(&rules, &mut energy, &mut ends, 6_000);
    let mut closed = open.clone();
    closed.close(&mut ends).unwrap();

    for snapshot in [&dialing, &open, &closed] {
        assert_eq!(&Link::decode(&snapshot.encode()).unwrap(), snapshot);
    }

    let dial_bytes = dialing.encode();
    let mut bad = dial_bytes.clone();
    bad[1] = 9; // 无效阶段
    assert!(Link::decode(&bad).is_err());
    let mut bad = dial_bytes.clone();
    bad[2] = 2; // 无效布尔值
    assert!(Link::decode(&bad).is_err());
    let mut bad = dial_bytes.clone();
    put_u64(&mut bad, 4 + 8 + 8, 6_001); // Dialing 阶段 last_ms > open_ms
    assert!(Link::decode(&bad).is_err());
    let mut bad = dial_bytes;
    put_u64(&mut bad, 4 + 8 * 5, 1); // reserved == 0 && delivered != 0
    assert!(Link::decode(&bad).is_err());

    let mut bad_open = open.encode();
    put_u64(&mut bad_open, 4 + 8 * 3, 2); // Open 阶段 reserved != seconds + 1
    assert!(Link::decode(&bad_open).is_err());

    let mut bad_closed = closed.encode();
    put_u64(&mut bad_closed, 4 + 8 * 4, 1); // Closed 阶段 locked != 0
    assert!(Link::decode(&bad_closed).is_err());

    let mut bad_target = closed.encode();
    put_u64(&mut bad_target, 4, 1u64 << 40); // 目标地址超出 40 位
    assert!(Link::decode(&bad_target).is_err());

    let bad_ends = Ends {
        sender_stock: u64::MAX,
        in_transit: 1,
        receiver_stock: 0,
        receiver_free: 0,
    };
    assert!(Ends::decode(&bad_ends.encode()).is_err());
}

#[test]
fn pocket_alloc_determinism_and_plot_codec_wiring() {
    // 不同插入顺序写入相同 (玩家 -> 序号) 映射时，编码字节序列完全一致。
    let mut alloc_a = PlotAllocations::default();
    assert_eq!(alloc_a.assign(u64::MAX), Some(0));
    assert_eq!(alloc_a.assign(10), Some(1));
    assert_eq!(alloc_a.assign(0), Some(2));
    assert_eq!(alloc_a.assign(10), Some(1));
    assert_eq!(alloc_a.len(), 3);

    let encoded = alloc_a.encode();
    let decoded = PlotAllocations::decode(&encoded).unwrap();
    assert_eq!(decoded, alloc_a);
    assert_eq!(decoded.encode(), encoded);

    // 破坏版本、数量超限、重复玩家、越界序号。
    let mut bad = encoded.clone();
    bad[0] = 0;
    assert!(PlotAllocations::decode(&bad).is_err());
    let mut bad = encoded.clone();
    put_u64(&mut bad, 1, u64::from(PLOT_LIMIT) + 1);
    assert!(PlotAllocations::decode(&bad).is_err());
    let mut bad = encoded.clone();
    put_u64(&mut bad, 9 + 12, 0); // 重复玩家 0
    assert!(PlotAllocations::decode(&bad).is_err());
    let mut bad = encoded;
    put_u32(&mut bad, 9 + 8, 3); // 序号 >= count
    assert!(PlotAllocations::decode(&bad).is_err());

    // 试验地块物品隔离与编解码校验。
    let mut plot = Plot::default();
    let real = |item: &str, count| Stack {
        item: item.to_owned(),
        count,
        origin: Origin::Real,
    };
    let real_ore = real("铁矿", 5);
    let virt_ore = Stack {
        item: "铁矿".to_owned(),
        count: 5,
        origin: Origin::Virtual,
    };
    assert!(!plot.record_produced(&real("", 1)));
    assert!(!plot.record_produced(&real("铁矿", 0)));
    assert!(!plot.record_produced(&virt_ore));
    assert!(plot.record_produced(&real_ore));
    assert!(!plot.record_produced(&real_ore));
    assert_eq!(plot.draw("铁矿", 3), None);

    let mut inv = vec![real_ore.clone(), virt_ore.clone()];
    plot.enter(&mut inv);
    assert!(plot.inside());
    assert_eq!(plot.locker(), std::slice::from_ref(&real_ore));
    assert_eq!(inv, vec![virt_ore.clone()]);
    assert_eq!(plot.draw("铁矿", 0), None);
    let drawn = plot.draw("铁矿", 4).unwrap();
    assert_eq!(transfer_out(&drawn), Err("虚拟物品不能离开试验地块"));
    assert_eq!(transfer_out(&real_ore), Ok(()));
    inv.push(drawn.clone());

    let mut reloaded = Plot::decode(&plot.encode()).unwrap();
    assert_eq!(reloaded, plot);
    assert_eq!(reloaded.leave(&mut inv), vec![virt_ore, drawn]);
    assert!(!reloaded.inside() && reloaded.locker().is_empty());
    assert_eq!(inv, vec![real_ore]);

    // 离开态携带非空寄存柜、重复生产记录、非法 UTF-8 均应被拒收。
    let mut bad_locker = plot.encode();
    bad_locker[1] = 0; // inside = false 但 locker 非空
    assert!(Plot::decode(&bad_locker).is_err());
    let mut bad_flag = plot.encode();
    bad_flag[1] = 2;
    assert!(Plot::decode(&bad_flag).is_err());
    let mut bad_utf8 = Vec::from([1u8, 0]);
    bad_utf8.extend(0u64.to_le_bytes()); // locker = 0
    bad_utf8.extend(1u64.to_le_bytes()); // produced = 1
    bad_utf8.extend(2u64.to_le_bytes());
    bad_utf8.extend([0xFF, 0xFE]);
    assert!(Plot::decode(&bad_utf8).is_err());
    let mut bad_dup = Vec::from([1u8, 0]);
    bad_dup.extend(0u64.to_le_bytes());
    bad_dup.extend(2u64.to_le_bytes());
    for _ in 0..2 {
        bad_dup.extend(1u64.to_le_bytes());
        bad_dup.push(b'a');
    }
    assert!(Plot::decode(&bad_dup).is_err());
}

#[test]
fn plot_contains_64bit_far_coord_boundaries() {
    let origins: [[i64; 3]; 3] = [
        [i64::MIN, i64::MIN + 5, i64::MIN + 10],
        [i64::MAX - 63, i64::MAX - 63, i64::MAX - 63],
        [(1i64 << 33) + 7, -(1i64 << 34) - 9, (1i64 << 35) + 1],
    ];

    for min in origins {
        let max = [min[0] + 63, min[1] + 63, min[2] + 63];
        assert!(Plot::contains(min, min));
        assert!(Plot::contains(min, max));
        for axis in 0..3 {
            if let Some(below) = min[axis].checked_sub(1) {
                let mut pos = min;
                pos[axis] = below;
                assert!(!Plot::contains(min, pos));
            }
            if let Some(above) = max[axis].checked_add(1) {
                let mut pos = max;
                pos[axis] = above;
                assert!(!Plot::contains(min, pos));
            }
        }
    }
}
