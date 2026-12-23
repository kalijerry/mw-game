//! 中继控制包处理：问好、登记、房间码查询与房主回包转发。
use super::{Relay, Room, CONTROL};
use crate::{
    code::{derive_room_code, ROOM_CODE_LEN},
    wire::{decode, encode, Message, Refusal},
    Outbound,
};
use std::net::SocketAddr;

impl Relay {
    pub(super) fn lookup_code(
        &mut self,
        from: SocketAddr,
        code: [u8; ROOM_CODE_LEN],
        now: u64,
    ) -> Vec<Outbound> {
        let found = self
            .rooms
            .iter()
            .enumerate()
            .find_map(|(i, r)| r.as_ref().filter(|r| r.code == code).map(|r| (i, r.host)));
        let Some((i, host)) = found else {
            return vec![Outbound {
                socket: CONTROL,
                to: from,
                data: encode(&Message::NotFound),
            }];
        };
        if !self.within_rate(i, crate::wire::LOOKUP_LEN, now) {
            return Vec::new();
        }
        let port = self.config.base_port + i as u16;
        vec![
            Outbound {
                socket: CONTROL,
                to: from,
                data: encode(&Message::Found {
                    port,
                    host,
                    client: from,
                }),
            },
            Outbound {
                socket: CONTROL,
                to: host,
                data: encode(&Message::Punch { peer: from }),
            },
        ]
    }

    pub(super) fn host_or_lookup(
        &mut self,
        from: SocketAddr,
        data: &[u8],
        now: u64,
    ) -> Vec<Outbound> {
        let reply = |message: Message<'_>| {
            vec![Outbound {
                socket: CONTROL,
                to: from,
                data: encode(&message),
            }]
        };
        let Some(message) = decode(data) else {
            return Vec::new();
        };
        match message {
            Message::Hello => reply(Message::Challenge {
                cookie: self.cookie(from),
            }),
            Message::Register { cookie, room, mac } => {
                if cookie != self.cookie(from) {
                    return reply(Message::Refused(Refusal::Cookie));
                }
                if !self.key_ok(&cookie, &room, &mac) {
                    return reply(Message::Refused(Refusal::Key));
                }
                let code = derive_room_code(&room);
                let clash = self
                    .rooms
                    .iter()
                    .flatten()
                    .any(|r| r.code == code && r.id != room);
                let Some(i) = (!clash).then(|| self.slot(&room)).flatten() else {
                    return reply(Message::Refused(Refusal::Full));
                };
                match self.rooms[i].as_mut() {
                    Some(held) => (held.host, held.seen) = (from, now),
                    None => {
                        self.rooms[i] = Some(Room {
                            id: room,
                            code,
                            host: from,
                            seen: now,
                            window: now,
                            used: 0,
                        })
                    }
                }
                reply(Message::Registered {
                    port: self.config.base_port + i as u16,
                })
            }
            Message::Lookup { code } => self.lookup_code(from, code, now),
            Message::Data { session, payload } => {
                let Some(entry) = self.sessions.get_mut(&session) else {
                    return Vec::new();
                };
                let (room, client) = (entry.room, entry.client);
                if self.rooms[room].as_ref().map(|r| r.host) != Some(from) {
                    return Vec::new();
                }
                (entry.seen, entry.answered) = (now, true);
                if !self.within_rate(room, payload.len(), now) {
                    return Vec::new();
                }
                vec![Outbound {
                    socket: room + 1,
                    to: client,
                    data: payload.to_vec(),
                }]
            }
            _ => Vec::new(),
        }
    }
}
