//! 从 `haul` 拆出：`arrive`、`dispatch`、`goods` 等。

use super::*;

impl Haul {
    /// 走一刻，到站的卸货；成形时进料口再发车。
    pub fn arrive(
        &mut self,
        floor: &Floor,
        aisles: &mut Aisles,
        line: &mut Line,
        io: &mut dyn HallIo,
    ) {
        self.clock += 1;
        for trip in &mut self.trips {
            trip.left_ms = trip.left_ms.saturating_sub(TICK_MS);
            if trip.left_ms > 0 {
                continue;
            }
            if !trip.outbound {
                line.offer(trip.res, std::mem::take(&mut trip.n));
            } else if floor.ports.get(&trip.to) == Some(&PortKind::Out) {
                trip.n -= io.push(trip.to, trip.res, trip.n).min(trip.n);
            } else {
                // 口拆了：货退回待发，改走别的口。
                *line.ledger.delivered.entry(trip.res).or_default() += std::mem::take(&mut trip.n);
            }
        }
        self.trips.retain(|t| t.n > 0);
        if floor.interior.is_none() {
            return;
        }
        for port in floor.ports(PortKind::In) {
            if !self.due(port) {
                continue;
            }
            let room = |res| floor.room(res, &self.trips, &line.ledger);
            for (res, mut left) in io.pull(port, LOAD, &room) {
                while left > 0 {
                    let n = left.min(CART);
                    left -= n;
                    match floor.device(res, false, self.sent) {
                        Some(to) => self.send(floor, aisles, (res, n), (port, to), false),
                        None => line.offer(res, n),
                    }
                }
            }
        }
    }

    /// 把产出的货装车发往出料口；流体直接进口。
    pub fn dispatch(
        &mut self,
        floor: &Floor,
        aisles: &mut Aisles,
        line: &mut Line,
        io: &mut dyn HallIo,
    ) {
        for port in floor.ports(PortKind::Out) {
            let ready: Vec<(Res, u64)> = line
                .ledger
                .delivered
                .iter()
                .map(|(&r, &n)| (r, n))
                .collect();
            let mut idle = !self.queued(port) && self.due(port);
            for (res, n) in ready {
                if matches!(res, Res::Fluid(_)) {
                    let put = io.push(port, res, n);
                    line.collect(res, put);
                    *self.shipped.entry(res).or_default() += put;
                } else if idle
                    && io.takes(port, res)
                    && (n >= LOAD || self.takes_turn(floor, io, res, port))
                {
                    idle = false;
                    let mut left = n.min(LOAD);
                    line.collect(res, left);
                    *self.shipped.entry(res).or_default() += left * 100;
                    if let Res::Item(item) = res {
                        *self.turns.entry(item).or_default() += 1;
                    }
                    while left > 0 {
                        let n = left.min(CART);
                        left -= n;
                        let from = floor.device(res, true, self.sent).unwrap_or(port);
                        self.send(floor, aisles, (res, n), (from, port), true);
                    }
                }
            }
        }
    }

    /// 路上的全部货。
    pub fn goods(&self) -> Stock {
        let mut out = Stock::new();
        for t in &self.trips {
            *out.entry(t.res).or_default() += t.n;
        }
        out
    }
}

impl PlantSite {
    /// 每个终端载入以来出厂的各种货（件数，流体每 100 毫升算一件），连同厂房类型编号。
    pub fn shipments(&self) -> impl Iterator<Item = (BlockPos, usize, Vec<(Res, u64)>)> + '_ {
        self.halls.iter().map(|(&at, hall)| {
            let goods = hall.haul.shipped.iter();
            let goods = goods.map(|(&res, &n)| (res, n / 100));
            (at, hall.kind, goods.collect())
        })
    }

    /// 某间厂房里正在路上的货，按发车先后；没有这个终端时为空。
    pub fn trips(&self, terminal: BlockPos) -> &[Trip] {
        let hall = self.halls.get(&terminal);
        hall.map_or(&[], |h| h.haul.trips.as_slice())
    }

    /// 全部在途货，连同车平走的高度：贴着顶棚，但不高出两头太多。
    pub fn carts(&self) -> impl Iterator<Item = (&Trip, Coord)> + '_ {
        self.halls.values().flat_map(|hall| {
            hall.haul.trips.iter().map(|trip| {
                let high = trip.from.y.max(trip.to.y);
                let device = if trip.outbound { trip.from } else { trip.to };
                let column = hall.formed.as_ref();
                let column = column.map_or(&[][..], |f| f.interior.column(device.x, device.z));
                let run = column
                    .iter()
                    .find(|&&(lo, hi)| (lo..=hi).contains(&device.y));
                let roof = run.map_or(high, |&(_, hi)| hi);
                (trip, roof.min(high + coord(RISE)).max(high))
            })
        })
    }
}
