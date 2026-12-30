//! 坐骑与载具快照的紧凑小端二进制读写实现。

use super::enums::{
    decode_role, decode_shell_armor, decode_shell_variant, decode_species, decode_vessel_kind,
    encode_role, encode_shell_variant, encode_species, encode_vessel_kind,
};
use super::{MountCodecError, MountSnapshotRecord, ShellSnapshot, TameProfile, VesselSnapshot};
use crate::sky_aqua_mount::{HarnessColor, SkyGliderState, TideShellState};
use crate::vessel_roster::{CaravanRoster, DrapeColor, PackBeastState, SteedTraits, VesselRoster};
use mw_coord::Coord;

const TAG_VESSEL: u8 = 1;
const TAG_TAMED_MOUNT: u8 = 2;
const TAG_SKY_GLIDER: u8 = 3;
const TAG_TIDE_SHELL: u8 = 4;
const TAG_CARAVAN: u8 = 5;

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    const fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    fn read_u8(&mut self) -> Result<u8, MountCodecError> {
        let &b = self.buf.get(self.pos).ok_or(MountCodecError::TooShort)?;
        self.pos += 1;
        Ok(b)
    }
    fn read_bool(&mut self, field: &'static str) -> Result<bool, MountCodecError> {
        match self.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            value => Err(MountCodecError::InvalidEnumValue { field, value }),
        }
    }
    fn read_u16(&mut self) -> Result<u16, MountCodecError> {
        Ok(u16::from_le_bytes(self.take::<2>()?))
    }
    fn read_u32(&mut self) -> Result<u32, MountCodecError> {
        Ok(u32::from_le_bytes(self.take::<4>()?))
    }
    fn read_u64(&mut self) -> Result<u64, MountCodecError> {
        Ok(u64::from_le_bytes(self.take::<8>()?))
    }
    fn read_pos(&mut self) -> Result<[Coord; 3], MountCodecError> {
        Ok([
            Coord::from_le_bytes(self.take::<8>()?),
            Coord::from_le_bytes(self.take::<8>()?),
            Coord::from_le_bytes(self.take::<8>()?),
        ])
    }
    fn read_opt_u64(&mut self, field: &'static str) -> Result<Option<u64>, MountCodecError> {
        if self.read_bool(field)? {
            Ok(Some(self.read_u64()?))
        } else {
            Ok(None)
        }
    }
    fn read_ids(&mut self) -> Result<Vec<u64>, MountCodecError> {
        let count = usize::from(self.read_u8()?);
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            out.push(self.read_u64()?);
        }
        Ok(out)
    }
    fn take<const N: usize>(&mut self) -> Result<[u8; N], MountCodecError> {
        let end = self.pos.checked_add(N).ok_or(MountCodecError::TooShort)?;
        let slice = self
            .buf
            .get(self.pos..end)
            .ok_or(MountCodecError::TooShort)?;
        self.pos = end;
        Ok(slice.try_into().unwrap())
    }
    fn finish(self) -> Result<(), MountCodecError> {
        let left = self.buf.len().saturating_sub(self.pos);
        if left == 0 {
            Ok(())
        } else {
            Err(MountCodecError::TrailingBytes(left))
        }
    }
}

fn write_pos(out: &mut Vec<u8>, pos: [Coord; 3]) {
    pos.iter()
        .for_each(|c| out.extend_from_slice(&c.to_le_bytes()));
}

fn write_opt_u64(out: &mut Vec<u8>, val: Option<u64>) {
    match val {
        Some(v) => {
            out.push(1);
            out.extend_from_slice(&v.to_le_bytes());
        }
        None => out.push(0),
    }
}

fn write_ids(out: &mut Vec<u8>, ids: &[u64]) {
    out.push(ids.len() as u8);
    ids.iter()
        .for_each(|id| out.extend_from_slice(&id.to_le_bytes()));
}

pub(super) fn write_record(rec: &MountSnapshotRecord, out: &mut Vec<u8>) -> u8 {
    match rec {
        MountSnapshotRecord::Vessel(v) => {
            out.extend_from_slice(&[encode_vessel_kind(v.roster.kind), v.occupied_cargo_slots]);
            write_opt_u64(out, v.roster.pilot);
            match v.roster.passenger {
                Some((id, role)) => {
                    out.push(1);
                    out.extend_from_slice(&id.to_le_bytes());
                    out.push(encode_role(role));
                }
                None => out.push(0),
            }
            write_opt_u64(out, v.roster.tow_anchor);
            write_pos(out, v.pos_mm);
            TAG_VESSEL
        }
        MountSnapshotRecord::TamedMount(t) => {
            out.extend_from_slice(&[encode_species(t.species), u8::from(t.tamed)]);
            write_opt_u64(out, t.owner_id);
            out.extend_from_slice(&[u8::from(t.saddled), t.armor_tier]);
            match t.steed_traits {
                Some(tr) => {
                    out.push(1);
                    out.extend_from_slice(&tr.max_hp.to_le_bytes());
                    out.extend_from_slice(&tr.speed_milli.to_le_bytes());
                    out.extend_from_slice(&tr.jump_milli.to_le_bytes());
                }
                None => out.push(0),
            }
            match t.pack_beast {
                Some(pb) => out.extend_from_slice(&[
                    1,
                    pb.strength,
                    pb.drape.map_or(0xFF, DrapeColor::code),
                    u8::from(pb.chested),
                ]),
                None => out.push(0),
            }
            write_pos(out, t.pos_mm);
            write_ids(out, &t.riders);
            TAG_TAMED_MOUNT
        }
        MountSnapshotRecord::SkyGlider(g) => {
            out.push(g.harness.map_or(0xFF, HarnessColor::code));
            write_pos(out, g.pos_mm);
            write_ids(out, &g.riders);
            TAG_SKY_GLIDER
        }
        MountSnapshotRecord::TideShell(s) => {
            out.extend_from_slice(&[
                encode_shell_variant(s.state.variant),
                s.state.armor.tier_rank(),
            ]);
            write_opt_u64(out, s.state.rider);
            out.extend_from_slice(&s.state.charge_ms.to_le_bytes());
            out.extend_from_slice(&s.state.cooldown_ms.to_le_bytes());
            out.extend_from_slice(&s.oxygen_ms.to_le_bytes());
            out.extend_from_slice(&s.oxygen_max_ms.to_le_bytes());
            write_pos(out, s.pos_mm);
            TAG_TIDE_SHELL
        }
        MountSnapshotRecord::Caravan(c) => {
            out.extend_from_slice(&c.leader_id.to_le_bytes());
            write_ids(out, &c.followers);
            TAG_CARAVAN
        }
    }
}

pub(super) fn read_record(tag: u8, payload: &[u8]) -> Result<MountSnapshotRecord, MountCodecError> {
    let mut r = Reader::new(payload);
    let rec = match tag {
        TAG_VESSEL => read_vessel(&mut r)?,
        TAG_TAMED_MOUNT => read_tame(&mut r)?,
        TAG_SKY_GLIDER => {
            let code = r.read_u8()?;
            let harness = if code == 0xFF {
                None
            } else {
                Some(
                    HarnessColor::new(code).ok_or(MountCodecError::InvalidEnumValue {
                        field: "harness_color",
                        value: code,
                    })?,
                )
            };
            let pos_mm = r.read_pos()?;
            MountSnapshotRecord::SkyGlider(SkyGliderState {
                harness,
                riders: r.read_ids()?,
                pos_mm,
            })
        }
        TAG_TIDE_SHELL => MountSnapshotRecord::TideShell(ShellSnapshot {
            state: TideShellState {
                variant: decode_shell_variant(r.read_u8()?)?,
                armor: decode_shell_armor(r.read_u8()?)?,
                rider: r.read_opt_u64("shell_rider_present")?,
                charge_ms: r.read_u32()?,
                cooldown_ms: r.read_u32()?,
            },
            oxygen_ms: r.read_u32()?,
            oxygen_max_ms: r.read_u32()?,
            pos_mm: r.read_pos()?,
        }),
        TAG_CARAVAN => MountSnapshotRecord::Caravan(CaravanRoster {
            leader_id: r.read_u64()?,
            followers: r.read_ids()?,
        }),
        other => return Err(MountCodecError::UnknownTag(other)),
    };
    r.finish()?;
    Ok(rec)
}

fn read_vessel(r: &mut Reader<'_>) -> Result<MountSnapshotRecord, MountCodecError> {
    let kind = decode_vessel_kind(r.read_u8()?)?;
    let occupied_cargo_slots = r.read_u8()?;
    let pilot = r.read_opt_u64("pilot_present")?;
    let passenger = if r.read_bool("passenger_present")? {
        Some((r.read_u64()?, decode_role(r.read_u8()?)?))
    } else {
        None
    };
    let tow_anchor = r.read_opt_u64("tow_anchor_present")?;
    Ok(MountSnapshotRecord::Vessel(VesselSnapshot {
        roster: VesselRoster {
            kind,
            pilot,
            passenger,
            tow_anchor,
        },
        pos_mm: r.read_pos()?,
        occupied_cargo_slots,
    }))
}

fn read_tame(r: &mut Reader<'_>) -> Result<MountSnapshotRecord, MountCodecError> {
    let species = decode_species(r.read_u8()?)?;
    let tamed = r.read_bool("tamed")?;
    let owner_id = r.read_opt_u64("owner_present")?;
    let saddled = r.read_bool("saddled")?;
    let armor_tier = r.read_u8()?;
    let steed_traits = if r.read_bool("steed_traits_present")? {
        Some(SteedTraits {
            max_hp: r.read_u16()?,
            speed_milli: r.read_u32()?,
            jump_milli: r.read_u32()?,
        })
    } else {
        None
    };
    let pack_beast = if r.read_bool("pack_beast_present")? {
        let strength = r.read_u8()?;
        let drape_code = r.read_u8()?;
        let drape = if drape_code == 0xFF {
            None
        } else {
            Some(
                DrapeColor::new(drape_code).ok_or(MountCodecError::InvalidEnumValue {
                    field: "drape_color",
                    value: drape_code,
                })?,
            )
        };
        Some(PackBeastState {
            strength,
            drape,
            chested: r.read_bool("pack_chested")?,
        })
    } else {
        None
    };
    let pos_mm = r.read_pos()?;
    Ok(MountSnapshotRecord::TamedMount(TameProfile {
        species,
        tamed,
        owner_id,
        saddled,
        armor_tier,
        steed_traits,
        pack_beast,
        pos_mm,
        riders: r.read_ids()?,
    }))
}
