//! 泵站命令处理与扩展状态编解码。

use crate::{codec, codec_ext, pump::Pump};
use mw_expedition::power::PowerPriority;
use mw_expedition::report::{BatchEvent, BatchEventKind};
use mw_expedition::rules::{Ledger, FREIGHT_LIFT};
use mw_runtime::sites::parse;

pub(crate) fn handle(p: &mut Pump, actor: u64, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
    match (op, args) {
        ("store", [item, n]) => {
            let r = p
                .drainage_order
                .deliver_exact(actor, item, parse(n)?, p.last_ms)?;
            record_delivery(p, actor, r.accepted);
            p.refresh_stop();
            Ok(Vec::new())
        }
        ("offer", [item, n]) => offer_drainage(p, actor, None, item, parse(n)?),
        ("offer", [item, n, req_id]) => {
            offer_drainage(p, actor, Some(parse(req_id)?), item, parse(n)?)
        }
        ("lift_store", [item, n]) => {
            let r = p
                .lift_order
                .deliver_exact(actor, item, parse(n)?, p.last_ms)?;
            record_delivery(p, actor, r.accepted);
            p.check_victory();
            Ok(Vec::new())
        }
        ("lift_offer", [item, n]) => offer_lift(p, actor, None, item, parse(n)?),
        ("lift_offer", [item, n, req_id]) => {
            offer_lift(p, actor, Some(parse(req_id)?), item, parse(n)?)
        }
        ("priority", [mode]) => {
            let next = match *mode {
                "pump" => PowerPriority::PumpFirst,
                "lift" => PowerPriority::LiftFirst,
                _ => return Err("配电优先级无效".into()),
            };
            p.drainage.priority = next;
            p.report.push(BatchEvent {
                at_ms: p.last_ms,
                kind: BatchEventKind::PriorityChanged,
                actor,
                qty: u32::from(next == PowerPriority::LiftFirst),
                reason: p.compute_stop_reason(),
            });
            p.refresh_stop();
            Ok(Vec::new())
        }
        ("lift", ["on"]) => {
            p.drainage.lift_requested = true;
            p.refresh_stop();
            Ok(Vec::new())
        }
        ("lift", ["off"]) => {
            p.drainage.lift_requested = false;
            p.refresh_stop();
            Ok(Vec::new())
        }
        ("cap", [w]) => {
            p.drainage.capacity_w = parse(w)?;
            p.refresh_stop();
            Ok(Vec::new())
        }
        ("output_free", ["inf"]) => {
            p.drainage.output_free_ml = None;
            p.refresh_stop();
            Ok(Vec::new())
        }
        ("output_free", [ml]) => {
            p.drainage.output_free_ml = Some(parse(ml)?);
            p.refresh_stop();
            Ok(Vec::new())
        }
        ("filter_add", [qty]) => {
            let q: u32 = parse(qty)?;
            p.service.receive_direct(q);
            record_event(p, actor, BatchEventKind::OrderArrived, q);
            p.refresh_stop();
            Ok(Vec::new())
        }
        ("filter_reserve", [qty]) => {
            p.service.set_reserved(parse(qty)?)?;
            Ok(Vec::new())
        }
        ("filter_process", [ml]) => {
            let done = p.service.process_water(parse(ml)?);
            p.refresh_stop();
            Ok(done.to_le_bytes().to_vec())
        }
        ("filter_request", [term]) => {
            let Some(o) = p.service.request_replenish(p.last_ms, parse(term)?) else {
                return Ok(Vec::new());
            };
            record_event(p, actor, BatchEventKind::OrderOpened, o.qty);
            let mut out = Vec::with_capacity(12);
            codec::put_u64(&mut out, o.id);
            out.extend(o.qty.to_le_bytes());
            Ok(out)
        }
        ("filter_accept", [id]) => {
            p.service.accept_order(parse(id)?)?;
            record_event(p, actor, BatchEventKind::OrderAccepted, 0);
            Ok(Vec::new())
        }
        ("filter_ship", [id]) => {
            p.service.ship_order(parse(id)?)?;
            record_event(p, actor, BatchEventKind::OrderShipped, 0);
            Ok(Vec::new())
        }
        ("filter_arrive", [id, receipt]) => {
            let applied = p.service.arrive_order(parse(id)?, parse(receipt)?)?;
            if applied {
                record_event(p, actor, BatchEventKind::OrderArrived, 0);
                p.refresh_stop();
            }
            Ok(vec![u8::from(applied)])
        }
        ("filter_cancel", [id]) => {
            let released = p.service.cancel_order(parse(id)?)?;
            record_event(p, actor, BatchEventKind::OrderCancelled, released);
            Ok(released.to_le_bytes().to_vec())
        }
        ("filter_window", [now_ms, min_ml]) => {
            let ok = p.service.advance_window(parse(now_ms)?, parse(min_ml)?);
            p.check_victory();
            Ok(vec![u8::from(ok)])
        }
        ("lighting_confirm", []) => {
            p.lighting_confirmed = true;
            p.check_victory();
            Ok(Vec::new())
        }
        ("world", _) => {
            p.answer(args)?;
            Ok(Vec::new())
        }
        ("done", _) => {
            drop(p.outbox.take_write(args)?);
            Ok(Vec::new())
        }
        _ => Err("泵站命令无效".into()),
    }
}

fn offer_drainage(
    p: &mut Pump,
    actor: u64,
    req_id: Option<u64>,
    item: &str,
    qty: u32,
) -> Result<Vec<u8>, String> {
    let r = match req_id {
        Some(id) => p
            .drainage_order
            .submit_once(actor, id, item, qty, p.last_ms),
        None => p.drainage_order.try_deliver(actor, item, qty, p.last_ms),
    }
    .map_err(|_| "交付参数无效")?;
    record_delivery(p, actor, r.accepted);
    p.refresh_stop();
    Ok(codec::put_receipt(
        r.accepted,
        r.returned,
        r.completed_now,
        r.duplicate,
        r.revision,
    ))
}

fn offer_lift(
    p: &mut Pump,
    actor: u64,
    req_id: Option<u64>,
    item: &str,
    qty: u32,
) -> Result<Vec<u8>, String> {
    let r = match req_id {
        Some(id) => p.lift_order.submit_once(actor, id, item, qty, p.last_ms),
        None => p.lift_order.try_deliver(actor, item, qty, p.last_ms),
    }
    .map_err(|_| "交付参数无效")?;
    record_delivery(p, actor, r.accepted);
    p.check_victory();
    Ok(codec::put_receipt(
        r.accepted,
        r.returned,
        r.completed_now,
        r.duplicate,
        r.revision,
    ))
}

fn record_delivery(p: &mut Pump, actor: u64, accepted: u32) {
    if accepted > 0 {
        record_event(p, actor, BatchEventKind::Delivered, accepted);
    }
}

fn record_event(p: &mut Pump, actor: u64, kind: BatchEventKind, qty: u32) {
    p.report.push(BatchEvent {
        at_ms: p.last_ms,
        kind,
        actor,
        qty,
        reason: p.compute_stop_reason(),
    });
}

pub(crate) fn encode_ext(p: &Pump, out: &mut Vec<u8>) {
    out.push(codec::EXT_TAG);
    codec::put_order_meta(out, &p.drainage_order);
    codec::put_ledger(out, p.lift_order.ledger());
    codec::put_order_meta(out, &p.lift_order);
    codec::put_opt_u64(out, p.drainage.output_free_ml);
    codec::put_u64(out, p.drainage.pumped_ml);
    codec::put_u64(out, p.drainage.lamp_run_ms);
    codec::put_u64(out, p.drainage.pump_run_ms);
    codec::put_u64(out, p.drainage.lift_run_ms);
    out.extend(p.drainage.capacity_w.to_le_bytes());
    codec_ext::put_priority(out, p.drainage.priority);
    out.push(u8::from(p.drainage.lift_requested));
    out.push(u8::from(p.lighting_confirmed));
    codec_ext::put_service(out, &p.service);
    codec_ext::put_victory(out, &p.victory);
    codec_ext::put_report(out, &p.report);
    codec::put_u64(out, p.last_ms);
}

pub(crate) fn decode_ext(p: &mut Pump, base: Ledger, b: &mut &[u8]) -> Result<(), String> {
    if codec::byte(b)? != codec::EXT_TAG {
        return Err("泵站存档尾部多余".into());
    }
    p.drainage_order = codec::order_meta(b, base)?;
    let lift_base = codec::ledger(b, &FREIGHT_LIFT)?;
    p.lift_order = codec::order_meta(b, lift_base)?;
    p.drainage.output_free_ml = codec::opt_u64(b)?;
    p.drainage.pumped_ml = codec::u64_le(b)?;
    p.drainage.lamp_run_ms = codec::u64_le(b)?;
    p.drainage.pump_run_ms = codec::u64_le(b)?;
    p.drainage.lift_run_ms = codec::u64_le(b)?;
    p.drainage.capacity_w = codec::number(b)?;
    p.drainage.priority = codec_ext::priority(b)?;
    p.drainage.lift_requested = codec::flag(b)?;
    p.lighting_confirmed = codec::flag(b)?;
    p.service = codec_ext::service(b)?;
    p.victory = codec_ext::victory(b)?;
    p.report = codec_ext::report(b)?;
    p.last_ms = codec::u64_le(b)?;
    if !b.is_empty() {
        return Err("泵站存档尾部多余".into());
    }
    Ok(())
}
