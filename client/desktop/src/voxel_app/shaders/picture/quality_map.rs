//! 单项画质在菜单和渲染器中的对应关系。
use super::{caps, QualityItem, QualityLevel};

pub(super) fn item(item: QualityItem) -> caps::Item {
    use caps::Item as To;
    use QualityItem as From;
    match item {
        From::Shadows => To::Shadows,
        From::CloudsFog => To::CloudsFog,
        From::Water => To::Water,
        From::MaterialDetail => To::MaterialDetail,
        From::VoxelRange => To::VoxelRange,
        From::VoxelReflection => To::VoxelReflection,
        From::LampShadows => To::LampShadows,
        From::IndirectLight => To::IndirectLight,
        From::HandLight => To::HandLight,
        From::ActorShadows => To::ActorShadows,
    }
}

pub(super) fn level(level: QualityLevel) -> caps::Level {
    match level {
        QualityLevel::Off => caps::Level::Off,
        QualityLevel::Low => caps::Level::Low,
        QualityLevel::Medium => caps::Level::Medium,
        QualityLevel::High => caps::Level::High,
        QualityLevel::Top => caps::Level::Top,
        QualityLevel::Cinema => caps::Level::Cinema,
    }
}
