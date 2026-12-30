//! 展示与陈列件存档编解码（展示框、盔甲架、花盆与饰纹陶罐）。

use crate::decor_display::{
    ArmorStand, DecoratedPot, DisplayFrame, FlowerPot, FrameFacing, FrameKind, PotFace, StandPose,
    StandSlot, FRAME_ROTATION_STEPS, POT_FACE_COUNT, STAND_POSE_COUNT,
};

use super::wire::{Reader, Writer};
use super::DecorPersistError;

pub(super) const TAG_FRAME: u8 = 4;
pub(super) const TAG_STAND: u8 = 5;
pub(super) const TAG_FLOWER_POT: u8 = 6;
pub(super) const TAG_DECORATED_POT: u8 = 7;

const STAND_SLOTS: [StandSlot; 6] = [
    StandSlot::Head,
    StandSlot::Chest,
    StandSlot::Legs,
    StandSlot::Feet,
    StandSlot::MainHand,
    StandSlot::OffHand,
];

const POT_FACES: [PotFace; POT_FACE_COUNT] =
    [PotFace::Front, PotFace::Right, PotFace::Back, PotFace::Left];

fn facing_to_u8(facing: FrameFacing) -> u8 {
    match facing {
        FrameFacing::Down => 0,
        FrameFacing::Up => 1,
        FrameFacing::North => 2,
        FrameFacing::South => 3,
        FrameFacing::West => 4,
        FrameFacing::East => 5,
    }
}

fn facing_from_u8(code: u8) -> Result<FrameFacing, DecorPersistError> {
    FrameFacing::ALL
        .get(usize::from(code))
        .copied()
        .ok_or(DecorPersistError::InvalidTag("frame_facing", code))
}

fn pose_to_u8(pose: StandPose) -> u8 {
    pose as u8
}

/// 编码物品展示框/发光展示框状态。
pub fn encode_display_frame(frame: &DisplayFrame) -> Vec<u8> {
    let mut w = Writer::new_record(TAG_FRAME);
    write_display_frame(&mut w, frame);
    w.finish()
}

pub(super) fn write_display_frame(w: &mut Writer, frame: &DisplayFrame) {
    let kind_code = match frame.kind {
        FrameKind::Standard => 0,
        FrameKind::Luminous => 1,
    };
    w.put_u8(kind_code);
    w.put_u8(facing_to_u8(frame.facing));
    w.put_bool(frame.is_invisible());
    w.put_u8(frame.rotation());
    w.put_opt_str(frame.item());
}

/// 解码物品展示框/发光展示框状态并校验旋转与物品一致性。
pub fn decode_display_frame(bytes: &[u8]) -> Result<DisplayFrame, DecorPersistError> {
    let mut r = Reader::new_record(bytes, TAG_FRAME, "display_frame")?;
    let frame = read_display_frame(&mut r)?;
    r.finish()?;
    Ok(frame)
}

pub(super) fn read_display_frame(r: &mut Reader<'_>) -> Result<DisplayFrame, DecorPersistError> {
    let kind = match r.take_u8()? {
        0 => FrameKind::Standard,
        1 => FrameKind::Luminous,
        other => return Err(DecorPersistError::InvalidTag("frame_kind", other)),
    };
    let facing = facing_from_u8(r.take_u8()?)?;
    let invisible = r.take_bool()?;
    let rotation = r.take_u8()?;
    if rotation >= FRAME_ROTATION_STEPS {
        return Err(DecorPersistError::InvalidRotation(rotation));
    }
    let item = r.take_opt_non_empty_str()?;
    if item.is_none() && rotation != 0 {
        return Err(DecorPersistError::InvalidRotation(rotation));
    }
    let mut frame = DisplayFrame::new(kind, facing);
    frame.set_invisible(invisible);
    if let Some(key) = item {
        let _ = frame.place_item(key);
        for _ in 0..rotation {
            let _ = frame.rotate();
        }
    }
    Ok(frame)
}

/// 编码盔甲架的姿态、标志位与 6 槽装备。
pub fn encode_armor_stand(stand: &ArmorStand) -> Vec<u8> {
    let mut w = Writer::new_record(TAG_STAND);
    write_armor_stand(&mut w, stand);
    w.finish()
}

pub(super) fn write_armor_stand(w: &mut Writer, stand: &ArmorStand) {
    let mut flags = 0u8;
    if stand.show_arms {
        flags |= 0b01;
    }
    if stand.has_base_plate {
        flags |= 0b10;
    }
    w.put_u8(pose_to_u8(stand.pose()));
    w.put_u8(flags);
    for slot in STAND_SLOTS {
        w.put_opt_str(stand.slot(slot));
    }
}

/// 解码盔甲架状态并通过槽位装备规则校验合法性。
pub fn decode_armor_stand(bytes: &[u8]) -> Result<ArmorStand, DecorPersistError> {
    let mut r = Reader::new_record(bytes, TAG_STAND, "armor_stand")?;
    let stand = read_armor_stand(&mut r)?;
    r.finish()?;
    Ok(stand)
}

pub(super) fn read_armor_stand(r: &mut Reader<'_>) -> Result<ArmorStand, DecorPersistError> {
    let pose_code = r.take_u8()?;
    if usize::from(pose_code) >= STAND_POSE_COUNT {
        return Err(DecorPersistError::InvalidTag("stand_pose", pose_code));
    }
    let flags = r.take_u8()?;
    if flags & !0b11 != 0 {
        return Err(DecorPersistError::InvalidTag("stand_flags", flags));
    }
    let mut stand = ArmorStand::new();
    stand.show_arms = flags & 0b01 != 0;
    stand.has_base_plate = flags & 0b10 != 0;
    for slot in STAND_SLOTS {
        let item = r.take_opt_non_empty_str()?;
        let _ = stand.equip(slot, item)?;
    }
    let _ = stand.apply_signal_pose(pose_code);
    Ok(stand)
}

/// 编码花盆栽植状态。
pub fn encode_flower_pot(pot: &FlowerPot) -> Vec<u8> {
    let mut w = Writer::new_record(TAG_FLOWER_POT);
    write_flower_pot(&mut w, pot);
    w.finish()
}

pub(super) fn write_flower_pot(w: &mut Writer, pot: &FlowerPot) {
    w.put_opt_str(pot.current());
}

/// 解码花盆状态并校验植物是否位于合法栽植表。
pub fn decode_flower_pot(bytes: &[u8]) -> Result<FlowerPot, DecorPersistError> {
    let mut r = Reader::new_record(bytes, TAG_FLOWER_POT, "flower_pot")?;
    let pot = read_flower_pot(&mut r)?;
    r.finish()?;
    Ok(pot)
}

pub(super) fn read_flower_pot(r: &mut Reader<'_>) -> Result<FlowerPot, DecorPersistError> {
    let mut pot = FlowerPot::new();
    if let Some(plant) = r.take_opt_non_empty_str()? {
        pot.plant(plant)?;
    }
    Ok(pot)
}

/// 编码饰纹陶罐的 4 面陶片、容量上限与单组储物。
pub fn encode_decorated_pot(pot: &DecoratedPot) -> Vec<u8> {
    let mut w = Writer::new_record(TAG_DECORATED_POT);
    write_decorated_pot(&mut w, pot);
    w.finish()
}

pub(super) fn write_decorated_pot(w: &mut Writer, pot: &DecoratedPot) {
    w.put_u16(pot.max_stack());
    for face in POT_FACES {
        w.put_opt_str(pot.shard(face));
    }
    match pot.stored() {
        Some((key, count)) => {
            w.put_bool(true);
            w.put_str(key);
            w.put_u16(count);
        }
        None => w.put_bool(false),
    }
}

/// 解码饰纹陶罐状态并校验容量上限与储物数量区间。
pub fn decode_decorated_pot(bytes: &[u8]) -> Result<DecoratedPot, DecorPersistError> {
    let mut r = Reader::new_record(bytes, TAG_DECORATED_POT, "decorated_pot")?;
    let pot = read_decorated_pot(&mut r)?;
    r.finish()?;
    Ok(pot)
}

pub(super) fn read_decorated_pot(r: &mut Reader<'_>) -> Result<DecoratedPot, DecorPersistError> {
    let max_stack = r.take_u16()?;
    let shards = [
        r.take_opt_non_empty_str()?,
        r.take_opt_non_empty_str()?,
        r.take_opt_non_empty_str()?,
        r.take_opt_non_empty_str()?,
    ];
    let mut pot = DecoratedPot::with_capacity(shards, max_stack)?;
    if r.take_bool()? {
        let key = r.take_non_empty_str()?;
        let count = r.take_u16()?;
        if count == 0 || count > max_stack {
            return Err(DecorPersistError::InvalidCount {
                field: "pot_stored",
                got: usize::from(count),
                max: usize::from(max_stack),
            });
        }
        let _ = pot.insert(&key, count)?;
    }
    Ok(pot)
}
