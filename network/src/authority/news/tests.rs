use super::*;
use crate::authority::wildlife::pick_fuses;
use mw_coord::coord;

#[test]
fn seen_and_news_round_trip_and_reject_bad_bytes() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let sample = vec![([-3, 4, 1_000_000], 3500), ([10, 20, 30], 100)];
    for inventory in [None, Some((9, false)), Some((9, true))] {
        let seen = Seen {
            inventory,
            death: 2,
            status: fingerprint("20 0"),
            chat: 4,
            scenes: 5,
            waypoints: 6,
            fuses: Seen::fuses_of(&sample),
            drops_rev: 8,
        };
        let raw = seen.encode();
        let back = rt.block_on(Seen::read_from(&mut raw.as_slice())).unwrap();
        assert_eq!(back, seen);
    }
    assert_eq!(Seen::fuses_of(&[]), 0);
    assert_ne!(Seen::fuses_of(&sample), 0);
    for fuses in [None, Some(Vec::new()), Some(sample)] {
        let news = News {
            inventory: true,
            life: false,
            chat: true,
            scenes: 77,
            chunks: vec![(ChunkPos::new(-3, 4, 1_000_000), 12)],
            waypoints: Some((3, vec![1, 2, 3])),
            fuses,
            drops_rev: 42,
        };
        let raw = news.encode();
        assert_eq!(News::decode(&raw).unwrap(), news);
        assert!(News::decode(&raw[..raw.len() - 1]).is_err());
    }
    assert!(News::decode(&[64, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());
    assert!(News::decode(&[32, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());
    assert!(News::decode(&[32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());
    let empty = News::none(9);
    assert!(empty.is_empty());
    assert_eq!(News::decode(&empty.encode()).unwrap(), empty);
    let mut bad_count = vec![16, 0, 0, 0, 0, 0, 0, 0, 0];
    bad_count.extend(((MAX_FUSES + 1) as u16).to_le_bytes());
    assert!(News::decode(&bad_count).is_err());
    let mut truncated_fuses = vec![16, 0, 0, 0, 0, 0, 0, 0, 0];
    truncated_fuses.extend(1u16.to_le_bytes());
    assert!(News::decode(&truncated_fuses).is_err());
}

#[test]
fn news_caps_encoded_fuses_when_given_thousands() {
    let many: Vec<([Coord; 3], u64)> = (0..2_000).map(|i| ([i, 0, 0], 100 + i as u64)).collect();
    let news = News {
        fuses: Some(many.clone()),
        ..News::default()
    };
    let back = News::decode(&news.encode()).unwrap();
    assert_eq!(back.fuses, Some(many[..MAX_FUSES].to_vec()));
}

#[test]
fn pick_fuses_caps_thousands_of_lit_charges_and_filters_visibility() {
    let far: Vec<([Coord; 3], u64)> = (0..2_000).map(|i| ([1000 + i, 0, 0], 50)).collect();
    let near_a: Vec<([Coord; 3], u64)> = (0..1_500)
        .map(|i| ([i % 8, 0, 0], 400 + i as u64))
        .collect();
    let near_b: Vec<([Coord; 3], u64)> = (0..1_500)
        .map(|i| ([i % 8, 1, 0], 100 + i as u64))
        .collect();
    let denied_chunk = ChunkPos::new(1, 0, 0);
    let picked = pick_fuses(
        [far, near_a, near_b],
        ChunkPos::new(0, 0, 0),
        [2, 2],
        MAX_FUSES,
        |c| c != denied_chunk,
    );
    assert_eq!(picked.len(), MAX_FUSES);
    assert!(picked.windows(2).all(|w| w[0].1 <= w[1].1));
    assert_eq!(picked[0], ([0, 1, 0], 100));
    assert!(picked.iter().all(|(p, _)| p[0] < 16));
}

#[test]
fn old_chunk_changes_are_dropped_from_the_front() {
    let mut host = NewsHost::default();
    let dim = DimensionId::main();
    assert_eq!(host.cursor(), 1);
    host.note(
        &dim,
        3,
        (0..LOG as i32 + 5).map(|x| ChunkPos::new(coord(x), 0, 0)),
    );
    assert_eq!(host.log.len(), LOG);
    assert_eq!(host.log[0].1.pos, ChunkPos::new(5, 0, 0));
    assert_eq!(host.cursor(), LOG as u64 + 6);
}

#[test]
fn waypoint_book_wire_limit_allows_max_book_and_rejects_oversized() {
    let at_cap = News {
        waypoints: Some((9, vec![0xab; wire::MAX_BOOK])),
        ..News::default()
    };
    assert_eq!(News::decode(&at_cap.encode()).unwrap(), at_cap);
    let mut too_big = vec![8, 0, 0, 0, 0, 0, 0, 0, 0];
    too_big.extend(9u64.to_le_bytes());
    too_big.extend(((wire::MAX_BOOK + 1) as u32).to_le_bytes());
    assert!(News::decode(&too_big).is_err());
}
