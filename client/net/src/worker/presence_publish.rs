//! 把一份在场回执拆成主线程要的几件事。
use super::{Instant, SessionEvent};
use mw_network::authority::Presence;
use std::sync::mpsc;

/// 把回复交给主线程，返回服务端承认的脚底位置。
pub(super) fn publish(events: &mpsc::Sender<SessionEvent>, reply: Presence) -> [f64; 3] {
    if let Some(held) = reply.held {
        let _ = events.send(SessionEvent::Held(held));
    }
    if let Some(armor) = reply.armor {
        let _ = events.send(SessionEvent::Armor(armor));
    }
    if let Some(dig) = reply.dig {
        let _ = events.send(SessionEvent::Dig(dig));
    }
    if let Some(locator) = reply.locator {
        let _ = events.send(SessionEvent::Locator(locator));
    }
    let wardrobe = reply.wardrobe;
    let _ = events.send(SessionEvent::Presence {
        settled: (reply.sequence, reply.turn),
        own: reply.pose,
        correction: None,
        why: reply.why,
        players: reply.players,
        received: Instant::now(),
    });
    if let Some(wardrobe) = wardrobe {
        let _ = events.send(SessionEvent::Wardrobe(wardrobe));
    }
    reply.pose.feet
}
