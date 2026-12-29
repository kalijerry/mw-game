use super::*;
use mw_factory_host::Current;

#[test]
fn deltas_survive_the_round_trip_and_bad_bytes_are_refused() {
    let at = BlockPos::new(-3, 7, 200);
    let deltas = vec![
        Delta::Put(SpaceKey(4), b"note".to_vec(), vec![(at, BlockId(9))]),
        Delta::Set(SpaceKey(4), vec![(at, BlockId(0))]),
        Delta::Remove(SpaceKey(2)),
        Delta::Voyage(vec![1, 0, 0, 0, 0]),
        Delta::Ring(SpaceKey(7), b"ring".to_vec()),
        Delta::Garden(SpaceKey(8), b"ring".to_vec()),
        Delta::Works(vec![
            Work::Haul(mw_factory_host::Haul {
                from: at,
                to: at.offset([1, 0, 0]),
                turn: 3,
            }),
            Work::Discard(at),
            Work::Current(Current::Meet(at, at.offset([2, 0, 0]))),
            Work::Current(Current::Part(at)),
            Work::Current(Current::Motor(at, 30)),
        ]),
    ];
    let bytes = encode_deltas(&deltas);
    assert_eq!(decode_deltas(&bytes).unwrap(), deltas);
    assert!(decode_deltas(&bytes[..bytes.len() - 1]).is_err());
    assert!(decode_deltas(&[bytes, vec![0]].concat()).is_err());
}
