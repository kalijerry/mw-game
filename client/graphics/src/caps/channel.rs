//! 画质和镜头要用到的画面通道。

/// 渲染里能单独有或没有的一样东西。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Channel {
    /// 场景以线性亮度写出，还没做色调映射。没有它就是已经处理成显示颜色了。
    LinearColor,
    /// 单采样、能读的场景深度。
    Depth,
    /// 太阳阴影图。
    SunShadow,
    /// 打光前先写好的几何贴图。
    Geometry,
    /// 相机周围的体素网格。
    VoxelGrid,
    /// 最近几盏灯的阴影图。
    LampMaps,
    /// 会动的灯和聚光灯清单。
    LocalLights,
}

impl Channel {
    /// 全部通道。
    pub const ALL: [Self; 7] = [
        Self::LinearColor,
        Self::Depth,
        Self::SunShadow,
        Self::Geometry,
        Self::VoxelGrid,
        Self::LampMaps,
        Self::LocalLights,
    ];

    /// 写进原因里的名字。
    pub const fn name(self) -> &'static str {
        match self {
            Self::LinearColor => "线性颜色",
            Self::Depth => "可读的场景深度",
            Self::SunShadow => "太阳阴影图",
            Self::Geometry => "几何贴图",
            Self::VoxelGrid => "体素网格",
            Self::LampMaps => "灯的阴影图",
            Self::LocalLights => "动态灯清单",
        }
    }
}

/// 一组通道。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Channels(u16);

impl Channels {
    /// 一个也没有：画面只有显示颜色。
    pub const NONE: Self = Self(0);
    /// 全都有。
    pub const ALL: Self = Self::of(&Channel::ALL);

    /// 由清单组成。
    pub const fn of(list: &[Channel]) -> Self {
        let (mut bits, mut k) = (0, 0);
        while k < list.len() {
            bits |= 1 << list[k] as u16;
            k += 1;
        }
        Self(bits)
    }

    /// 加上一个。
    #[must_use]
    pub const fn with(self, channel: Channel) -> Self {
        Self(self.0 | 1 << channel as u16)
    }

    /// 去掉一个。
    #[must_use]
    pub const fn without(self, channel: Channel) -> Self {
        Self(self.0 & !(1 << channel as u16))
    }

    /// 有没有这一个。
    pub const fn has(self, channel: Channel) -> bool {
        self.0 & 1 << channel as u16 != 0
    }

    /// `needs` 里第一个缺的，都有时为 `None`。
    pub fn lacks(self, needs: Self) -> Option<Channel> {
        Channel::ALL
            .into_iter()
            .find(|c| needs.has(*c) && !self.has(*c))
    }
}
