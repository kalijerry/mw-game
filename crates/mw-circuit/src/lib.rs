//! 信号电路的方块与规则：把世界里的方块接到 [`mw_signal`] 的电路核心上，单机与服务端共用。
//!
//! - [`Piece`]：电路方块的种类与外观，和方块全名一一对应；[`Pieces`] 是按方块编号查的表；
//! - [`register_blocks`]：登记方块；[`activate`]：右键后换成哪一种；
//! - [`Site`]：一个维度的全部电路。宿主把方块变化告诉它，每帧或每刻推进一次，
//!   再把返回的外观改动写回世界。
//!
//! - [`Site::set_port`]：机器一类的方块把自己的某几面接进电路，见 [`PortInput`]；
//! - [`Site::held_every`]：漏斗一类按周期动作的方块，各周期边界上谁被信号停住。
//! - [`Site::sense`]：报告时间与周围情况给传感器（[`Sensor`]）；
//! - [`Site::fill`]：把框里的电路或另一片芯片的内容装进芯片；[`Site::program`] 直接装图纸。
//!
//! 强度、延时和锁存状态都在 [`Site`] 里，随它自己的存档域保存；方块名只记设置和外观。
//! 外观限量更新，所以电路翻得再快，换方块、重算光照和联网的开销也有上限。
//! 本包不认识任何宿主，也不读墙钟。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod blocks;
mod compare;
mod extra_blocks;
mod note_block;
mod piece;
mod sensor;
mod sheet;
mod site;
mod site_capture;
mod site_chip;
mod site_extra;
mod site_hold;
mod site_look;
mod site_observer;
mod site_port;
mod site_save;
mod site_switch;
mod site_vibration;
mod tone;
mod tripwire;

pub use blocks::{
    register_actuator_blocks, register_blocks, register_note_block, register_observer_blocks,
    register_piston_blocks, Pieces,
};
pub use compare::{container_level, crafter_level, reading_level, CompareReading};
pub use extra_blocks::{
    register_extra_signal_blocks, PlateKind, COPPER_BULB_TIERS, IRON_DOORS, IRON_TRAPDOORS,
    RESONANCE_CRYSTAL, SIGNAL_BLOCK, TRAPPED_CHEST,
};
pub use mw_signal::{
    line_blocked_by_wool, offset_cell_checked, piston_face_from_block_name,
    plan_sticky_piston_push, sensor_accepts, within_vibration_radius, Cell, Change, NotePitch,
    PistonAction, StickyKind, VibrationEvent, VibrationKind, FACES, MAX_RESONANCE_HOPS,
    MAX_VIBRATION_EVENTS_PER_STEP, VIBRATION_RADIUS,
};
pub use note_block::{
    head_voice_for_block, instrument_for_block, note_pitch_color, resolve_note_voice, HeadVoice,
    NoteBank, NoteEvent, NoteInstrument, NoteVoice, NOTE_DOMAIN,
};
pub use piece::{activate, Gate, Look, Piece, Switch, COLORS, RECEIVERS};
pub use sensor::{Senses, Sensor, MOB_RADIUS, PLAYER_RADIUS, PULSE_STEPS};
pub use sheet::{SheetError, SHEET_CELLS, SHEET_SIDE};
pub use site::{Output, Site, BUTTON_STEPS, LOOK_BUDGET, LOOK_STEPS, STEP_MS};
pub use site_chip::{ChipSource, CHIP_RATE};
pub use site_port::{PortInput, LINK_MS};
pub use site_save::DOMAIN;
pub use site_vibration::{SignalProbe, VIBRATION_PULSE_STEPS};
pub use tone::Tone;
pub use tripwire::{
    evaluate_tripwires, hook_face, opposite_front, scan_tripwire_line, MAX_TRIPWIRE_LEN,
};
