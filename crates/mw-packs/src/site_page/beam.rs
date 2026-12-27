//! 离子源的页面：这条束线的各个终端收没收到束，没收到是为什么。

use super::{SitePage, SiteValue};
use mw_beam::{Fault, Reject};
use mw_mod_beam::{Status, Why};

/// 离子源页面。`all` 是世界里全部终端此刻的读数。
pub fn beam_page(all: &[Status]) -> SitePage {
    let row = |key: &'static str, value: String| (key.into(), SiteValue::Text(value));
    let served = all.iter().filter(|s| s.is_ok()).count();
    let mut rows = vec![row("beam_served", format!("{served} / {}", all.len()))];
    for status in all {
        rows.push(match *status {
            Ok(rate) => row("beam_rate", format!("{}%", rate / 10)),
            Err(Why::NoLine) => row("beam_no_line", String::new()),
            Err(Why::Ring(Fault::RingOpen)) => row("beam_ring_open", String::new()),
            Err(Why::Ring(Fault::BendOutsideRing)) => row("beam_bend_outside", String::new()),
            Err(Why::Ring(Fault::TooStiff { limit })) => row("beam_too_stiff", limit.to_string()),
            Err(Why::Beam(Reject::WrongParticle)) => row("beam_wrong_particle", String::new()),
            Err(Why::Beam(Reject::NeedsRing)) => row("beam_needs_ring", String::new()),
            Err(Why::Beam(Reject::TooSoft { least })) => row("beam_too_soft", least.to_string()),
            Err(Why::Beam(Reject::TooHard { most })) => row("beam_too_hard", most.to_string()),
            Err(Why::Beam(Reject::TooWeak)) => row("beam_too_weak", String::new()),
        });
    }
    SitePage {
        kind: "beam".into(),
        rows,
        actions: Vec::new(),
    }
}
