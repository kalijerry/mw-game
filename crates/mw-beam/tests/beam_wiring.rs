//! 束流跨模块接线集成测试：覆盖聚焦跨段传递、引出运输、环几何上限、
//! 终端校验优先级与边界值、分时共享边界和确定性。

use mw_beam::{
    shared, transport, Beam, Fault, Particle, Piece, Reject, Terminal, CAVITY_MEV, FOCUS_SPAN,
    MIN_BENDS, MIN_INTENSITY, RING_TURNS,
};
use Piece::{Bend, Cavity, Pipe, Quad};

fn beam(particle: Particle, energy: u32, intensity: u32, from_ring: bool) -> Beam {
    Beam {
        particle,
        energy,
        intensity,
        from_ring,
    }
}

fn square_ring(side: usize, tier: u8) -> Vec<Piece> {
    let mut ring = Vec::new();
    for _ in 0..MIN_BENDS {
        ring.extend(std::iter::repeat_n(Pipe, side));
        ring.push(Bend(tier));
    }
    ring
}

#[test]
fn focus_span_and_overfocus_follow_exact_integer_rules() {
    let at_span = vec![Pipe; FOCUS_SPAN as usize];
    let over_span = vec![Pipe; FOCUS_SPAN as usize + 1];
    let intensity = |p: &[Piece]| transport(Particle::Proton, p, None).unwrap().intensity;

    // 恰好 FOCUS_SPAN (4) 段不失焦；第 5 段丢 80‰。
    assert_eq!(intensity(&at_span), 1000);
    assert_eq!(intensity(&over_span), 920);
    // 紧挨着的聚焦磁铁每多一块丢 50‰（整数截断）。
    assert_eq!(intensity(&[Quad, Quad]), 950);
    assert_eq!(intensity(&[Quad, Quad, Quad]), 902);
}

#[test]
fn focus_state_carries_from_injector_into_ring() {
    let injector = [Pipe, Pipe, Pipe];
    let ring_quad = [
        Quad,
        Pipe,
        Bend(1),
        Quad,
        Pipe,
        Bend(1),
        Quad,
        Pipe,
        Bend(1),
        Quad,
        Pipe,
        Bend(1),
    ];
    let mut ring_pipe = ring_quad;
    ring_pipe[0] = Pipe;

    let lost = transport(Particle::Proton, &injector, Some(&ring_pipe)).unwrap();
    let kept = transport(Particle::Proton, &injector, Some(&ring_quad)).unwrap();

    // 注入段已有 3 段未聚焦；进入环后再走第 2 段 Pipe 即超过 FOCUS_SPAN (4)。
    assert!(lost.intensity < 1000);
    assert_eq!(kept.intensity, 1000);
    assert!(lost.from_ring && kept.from_ring);
}

#[test]
fn ring_limit_uses_weakest_bend_and_shortest_wrapped_straight() {
    // 环长 9，两块相邻弯铁 wrap-around 间距为 0，按至少 1 段算（上限 120）。
    let adjacent = [
        Pipe,
        Pipe,
        Bend(2),
        Pipe,
        Pipe,
        Bend(2),
        Pipe,
        Bend(2),
        Bend(2),
    ];
    let at_limit = [Cavity; 12];
    let over_limit = [Cavity; 13];
    assert_eq!(
        transport(Particle::Proton, &at_limit, Some(&adjacent))
            .unwrap()
            .energy,
        120
    );
    assert_eq!(
        transport(Particle::Proton, &over_limit, Some(&adjacent)),
        Err(Fault::TooStiff { limit: 120 })
    );

    // 只要环里有一块 1 档弯铁，整体按最弱磁铁 (40 MeV/段) 计算上限。
    let mut mixed = square_ring(2, 2);
    mixed[2] = Bend(1);
    assert_eq!(
        transport(Particle::Proton, &[Cavity; 9], Some(&mixed)),
        Err(Fault::TooStiff { limit: 80 })
    );

    // 注入段里哪怕有环，也不能放弯转磁铁。
    let valid_ring = square_ring(2, 2);
    assert_eq!(
        transport(Particle::Proton, &[Cavity, Bend(1)], Some(&valid_ring)),
        Err(Fault::BendOutsideRing)
    );
}

#[test]
fn ring_energy_gain_uses_ring_turns_and_clamps_to_limit() {
    let mut small = square_ring(2, 1); // limit = 40 * 2 = 80
    small[0] = Cavity;
    let clamped = transport(Particle::Proton, &[Cavity], Some(&small)).unwrap();
    const { assert!(CAVITY_MEV + CAVITY_MEV * RING_TURNS > 80) };
    assert_eq!(clamped.energy, 80);

    let mut large = square_ring(4, 2); // limit = 120 * 4 = 480
    large[0] = Cavity;
    let boost = transport(Particle::Proton, &[Cavity, Cavity], Some(&large)).unwrap();
    assert_eq!(boost.energy, 2 * CAVITY_MEV + CAVITY_MEV * RING_TURNS);
}

#[test]
fn bend_tier_zero_and_above_two_match_documented_clamp() {
    let p = Particle::Proton;
    let hot_t1 = [Cavity; 9];
    let hot_t2 = [Cavity; 25];
    assert_eq!(
        transport(p, &hot_t1, Some(&square_ring(2, 0))),
        transport(p, &hot_t1, Some(&square_ring(2, 1)))
    );
    assert_eq!(
        transport(p, &hot_t2, Some(&square_ring(2, 2))),
        transport(p, &hot_t2, Some(&square_ring(2, 5)))
    );
    assert_eq!(
        transport(p, &[], Some(&[Bend(1); MIN_BENDS - 1])),
        Err(Fault::RingOpen)
    );
}

#[test]
fn beam_carry_resets_focus_and_can_starve_terminal() {
    let ring = [
        Quad,
        Pipe,
        Bend(2),
        Quad,
        Pipe,
        Bend(2),
        Quad,
        Pipe,
        Bend(2),
        Quad,
        Pipe,
        Bend(2),
    ];
    let inj = [Quad, Cavity, Cavity, Cavity];
    let extracted = transport(Particle::Proton, &inj, Some(&ring)).unwrap();
    assert_eq!(extracted.intensity, 1000);

    let short_line = extracted.carry(&[Pipe; FOCUS_SPAN as usize]);
    assert_eq!(short_line, extracted);

    let long_line = extracted.carry(&[Pipe; 20]);
    assert!(long_line.intensity < MIN_INTENSITY);
    assert_eq!(Terminal::Implant.rate(&long_line), Err(Reject::TooWeak));

    assert_eq!(extracted.carry(&[Quad, Quad]).intensity, 950);
}

#[test]
fn terminal_energy_windows_and_rejection_precedence() {
    let p = Particle::Proton;
    let e = Particle::Electron;

    let ranged_cases = [
        (Terminal::Implant, 10, 60),
        (Terminal::Isotope, 80, 200),
        (Terminal::Heavy, 200, 300),
    ];
    for (term, least, most) in ranged_cases {
        assert_eq!(
            term.rate(&beam(p, least - 1, 500, false)),
            Err(Reject::TooSoft { least })
        );
        assert_eq!(term.rate(&beam(p, least, 500, false)), Ok(500));
        assert_eq!(term.rate(&beam(p, most, 500, false)), Ok(500));
        assert_eq!(
            term.rate(&beam(p, most + 1, 500, false)),
            Err(Reject::TooHard { most })
        );
    }

    for term in [Terminal::Radiography, Terminal::Antimatter] {
        assert_eq!(
            term.rate(&beam(p, 299, 500, false)),
            Err(Reject::TooSoft { least: 300 })
        );
        assert_eq!(term.rate(&beam(p, 300, 500, false)), Ok(500));
        assert_eq!(term.rate(&beam(p, u32::MAX, 500, false)), Ok(500));
    }

    // Lithography 拒绝优先级：WrongParticle > NeedsRing > TooSoft > TooWeak。
    let lith = Terminal::Lithography;
    assert_eq!(
        lith.rate(&beam(p, 10, 0, false)),
        Err(Reject::WrongParticle)
    );
    assert_eq!(lith.rate(&beam(e, 10, 0, false)), Err(Reject::NeedsRing));
    assert_eq!(
        lith.rate(&beam(e, 99, 0, true)),
        Err(Reject::TooSoft { least: 100 })
    );
    assert_eq!(
        lith.rate(&beam(e, 100, MIN_INTENSITY - 1, true)),
        Err(Reject::TooWeak)
    );
    assert_eq!(
        lith.rate(&beam(e, 100, MIN_INTENSITY, true)),
        Ok(MIN_INTENSITY)
    );
}

#[test]
fn shared_handles_zero_terminals_truncation_and_min_intensity() {
    assert_eq!(shared(MIN_INTENSITY, 0), Ok(MIN_INTENSITY));
    assert_eq!(shared(MIN_INTENSITY - 1, 0), Err(Reject::TooWeak));
    assert_eq!(shared(901, 3), Ok(300));
    assert_eq!(shared(899, 3), Err(Reject::TooWeak));
    assert_eq!(shared(1000, 3), Ok(333));
}

#[test]
fn transport_carry_and_rating_are_deterministic() {
    let injector = [Quad, Cavity, Cavity, Cavity, Pipe, Pipe];
    let ring = square_ring(3, 2);
    let tail = [Pipe, Pipe, Pipe, Pipe, Pipe, Quad];
    let first = transport(Particle::Electron, &injector, Some(&ring))
        .unwrap()
        .carry(&tail);
    let first_rate = Terminal::Lithography.rate(&first);

    for _ in 0..8 {
        let again = transport(Particle::Electron, &injector, Some(&ring))
            .unwrap()
            .carry(&tail);
        assert_eq!(again, first);
        assert_eq!(Terminal::Lithography.rate(&again), first_rate);
    }
}
