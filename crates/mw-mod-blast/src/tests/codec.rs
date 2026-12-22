use super::*;
use crate::{decode_v1, encode_v1};

/// 炸到一半存档再读回，与一口气炸完相同。
#[test]
fn saving_mid_blast_does_not_change_the_outcome() {
    let play = |save: bool| {
        let mut land = Land::new(48);
        let sites = cube(12, [-6, -8, -6]);
        land.charge(&sites);
        let mut s = fire(&land, &sites[..200]);
        let mut busy = 0;
        while !s.is_idle() {
            let now = s.now_ms() + STEP_MS;
            land.step(&mut s, now);
            if save {
                let bytes = encode_v1(&s);
                busy += usize::from(s.wave.as_ref().is_some_and(|w| !w.settled()));
                s = decode_v1(&bytes).unwrap();
                assert_eq!(encode_v1(&s), bytes);
            }
        }
        assert!(!save || busy > 3, "要在传播途中存过档");
        land.over
    };
    assert!(play(false) == play(true));
}

#[test]
fn damaged_bytes_are_rejected() {
    let mut land = Land::new(32);
    let sites = cube(9, [0, -9, 0]);
    land.charge(&sites);
    let mut s = fire(&land, &sites);
    s.advance(&land, STEP_MS);
    assert!(!s.wave.as_ref().unwrap().settled());
    let bytes = encode_v1(&s);
    for cut in (0..bytes.len()).step_by(997) {
        assert!(decode_v1(&bytes[..cut]).is_err());
    }
    let mut long = bytes.clone();
    long.push(0);
    assert!(decode_v1(&long).is_err());
}
