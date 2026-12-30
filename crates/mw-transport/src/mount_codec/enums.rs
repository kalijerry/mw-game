//! 坐骑与载具快照枚举字节映射。

use super::MountCodecError;
use crate::sky_aqua_mount::{ShellArmorTier, ShellVariant};
use crate::vessel_roster::{MountSpecies, OccupantRole, VesselKind};

pub(super) const fn encode_vessel_kind(k: VesselKind) -> u8 {
    match k {
        VesselKind::HullBoat => 0,
        VesselKind::BambooRaft => 1,
        VesselKind::ChestBoat => 2,
        VesselKind::ChestRaft => 3,
    }
}

pub(super) const fn decode_vessel_kind(v: u8) -> Result<VesselKind, MountCodecError> {
    match v {
        0 => Ok(VesselKind::HullBoat),
        1 => Ok(VesselKind::BambooRaft),
        2 => Ok(VesselKind::ChestBoat),
        3 => Ok(VesselKind::ChestRaft),
        value => Err(MountCodecError::InvalidEnumValue {
            field: "vessel_kind",
            value,
        }),
    }
}

pub(super) const fn encode_role(r: OccupantRole) -> u8 {
    match r {
        OccupantRole::Pilot => 0,
        OccupantRole::PlayerPassenger => 1,
        OccupantRole::Settler => 2,
        OccupantRole::Fauna => 3,
        OccupantRole::Hostile => 4,
    }
}

pub(super) const fn decode_role(v: u8) -> Result<OccupantRole, MountCodecError> {
    match v {
        0 => Ok(OccupantRole::Pilot),
        1 => Ok(OccupantRole::PlayerPassenger),
        2 => Ok(OccupantRole::Settler),
        3 => Ok(OccupantRole::Fauna),
        4 => Ok(OccupantRole::Hostile),
        value => Err(MountCodecError::InvalidEnumValue {
            field: "occupant_role",
            value,
        }),
    }
}

pub(super) const fn encode_species(s: MountSpecies) -> u8 {
    match s {
        MountSpecies::Steed => 0,
        MountSpecies::Burro => 1,
        MountSpecies::Mule => 2,
        MountSpecies::DesertCamel => 3,
        MountSpecies::AridCamel => 4,
        MountSpecies::PackBeast => 5,
        MountSpecies::Hog => 6,
        MountSpecies::MagmaWalker => 7,
    }
}

pub(super) const fn decode_species(v: u8) -> Result<MountSpecies, MountCodecError> {
    match v {
        0 => Ok(MountSpecies::Steed),
        1 => Ok(MountSpecies::Burro),
        2 => Ok(MountSpecies::Mule),
        3 => Ok(MountSpecies::DesertCamel),
        4 => Ok(MountSpecies::AridCamel),
        5 => Ok(MountSpecies::PackBeast),
        6 => Ok(MountSpecies::Hog),
        7 => Ok(MountSpecies::MagmaWalker),
        value => Err(MountCodecError::InvalidEnumValue {
            field: "mount_species",
            value,
        }),
    }
}

pub(super) const fn encode_shell_variant(v: ShellVariant) -> u8 {
    match v {
        ShellVariant::Living => 0,
        ShellVariant::Undead => 1,
    }
}

pub(super) const fn decode_shell_variant(v: u8) -> Result<ShellVariant, MountCodecError> {
    match v {
        0 => Ok(ShellVariant::Living),
        1 => Ok(ShellVariant::Undead),
        value => Err(MountCodecError::InvalidEnumValue {
            field: "shell_variant",
            value,
        }),
    }
}

pub(super) const fn decode_shell_armor(v: u8) -> Result<ShellArmorTier, MountCodecError> {
    match v {
        0 => Ok(ShellArmorTier::None),
        1 => Ok(ShellArmorTier::Copper),
        2 => Ok(ShellArmorTier::Iron),
        3 => Ok(ShellArmorTier::Gold),
        4 => Ok(ShellArmorTier::Crystal),
        5 => Ok(ShellArmorTier::Fireproof),
        value => Err(MountCodecError::InvalidEnumValue {
            field: "shell_armor",
            value,
        }),
    }
}
