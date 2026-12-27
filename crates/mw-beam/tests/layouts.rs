//! 摆法好坏的比较：聚焦间距、环的大小和磁铁档位、终端对束的要求。

use mw_beam::{shared, transport, Fault, Particle, Piece, Reject, Terminal};

use Piece::{Bend, Cavity, Pipe, Quad};

/// 四条直边各 `side` 段的环，弯转磁铁档位 `tier`，直边里隔着放加速腔和聚焦磁铁。
fn ring(side: usize, tier: u8) -> Vec<Piece> {
    let straight = [Quad, Cavity, Pipe, Pipe];
    let mut out = Vec::new();
    for _ in 0..4 {
        out.extend(straight.iter().copied().cycle().take(side));
        out.push(Bend(tier));
    }
    out
}

#[test]
fn spaced_focusing_keeps_the_beam_and_bad_spacing_loses_it() {
    let good = [Quad, Cavity, Cavity, Cavity, Quad, Cavity, Cavity, Cavity];
    let bad = [Cavity, Cavity, Cavity, Cavity, Cavity, Cavity, Quad, Quad];
    let p = |pieces: &[Piece]| transport(Particle::Proton, pieces, None).unwrap();
    assert_eq!(p(&good).intensity, 1000);
    assert!(p(&bad).intensity < 900);
    assert_eq!(p(&good).energy, p(&bad).energy);
}

#[test]
fn a_bigger_ring_or_stronger_magnets_reach_higher_energy() {
    let inject = [Quad, Cavity, Cavity];
    let energy = |side, tier| {
        transport(Particle::Proton, &inject, Some(&ring(side, tier)))
            .unwrap()
            .energy
    };
    assert_eq!(energy(2, 1), 80);
    assert_eq!(energy(4, 1), 160);
    assert_eq!(energy(4, 2), 340);
}

#[test]
fn broken_lines_say_why() {
    let p = Particle::Proton;
    assert_eq!(transport(p, &[Bend(1)], None), Err(Fault::BendOutsideRing));
    let three = [Bend(1), Pipe, Bend(1), Pipe, Bend(1)];
    assert_eq!(transport(p, &[], Some(&three)), Err(Fault::RingOpen));
    let hot = [Cavity; 9];
    assert_eq!(
        transport(p, &hot, Some(&ring(2, 1))),
        Err(Fault::TooStiff { limit: 80 })
    );
}

#[test]
fn each_terminal_takes_its_own_beam() {
    let line = |particle, cavities: usize| {
        let mut pieces = vec![Quad];
        pieces.extend(std::iter::repeat_n(Cavity, cavities));
        transport(particle, &pieces, None).unwrap()
    };
    let soft = line(Particle::Proton, 3);
    assert_eq!(Terminal::Implant.rate(&soft), Ok(1000));
    assert_eq!(
        Terminal::Isotope.rate(&soft),
        Err(Reject::TooSoft { least: 80 })
    );
    let electrons = line(Particle::Electron, 4);
    assert_eq!(
        Terminal::Lithography.rate(&electrons),
        Err(Reject::NeedsRing)
    );
    assert_eq!(
        Terminal::Implant.rate(&electrons),
        Err(Reject::WrongParticle)
    );
    let stored = transport(Particle::Electron, &[Quad, Cavity], Some(&ring(4, 1))).unwrap();
    assert!(Terminal::Lithography.rate(&stored).is_ok());
    assert_eq!(shared(900, 3), Ok(300));
    assert_eq!(shared(900, 4), Err(Reject::TooWeak));
}
