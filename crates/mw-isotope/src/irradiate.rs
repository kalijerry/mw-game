//! 辐照：时间越长目标产物越接近饱和，超过窗口后杂质开始多起来。

/// 一种成品。时间单位都是游戏毫秒。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Product {
    /// 长寿命，做热源。
    Heat,
    /// 中等寿命，做射线探伤源。
    Gauge,
    /// 短寿命，做示踪剂。
    Tracer,
}

impl Product {
    pub const ALL: [Product; 3] = [Product::Heat, Product::Gauge, Product::Tracer];

    /// 半衰期。
    pub const fn half_life_ms(self) -> u64 {
        match self {
            Product::Heat => 14_400_000,
            Product::Gauge => 3_600_000,
            Product::Tracer => 600_000,
        }
    }

    /// 产额到一半饱和值所需的堆内辐照时间。
    const fn build_ms(self) -> u64 {
        match self {
            Product::Heat => 600_000,
            Product::Gauge => 240_000,
            Product::Tracer => 60_000,
        }
    }
}

/// 在哪里照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Irradiator {
    /// 堆内：一次装得多，时间长，不另外耗电。
    Reactor,
    /// 束流靶站：一次一件，时间减为四分之一，费电。
    Beam,
}

impl Irradiator {
    /// 一次最多装几件。
    pub const fn capacity(self) -> u32 {
        match self {
            Irradiator::Reactor => 8,
            Irradiator::Beam => 1,
        }
    }

    /// 每件每秒耗电单位。
    pub const fn power(self) -> u64 {
        match self {
            Irradiator::Reactor => 0,
            Irradiator::Beam => 400,
        }
    }

    const fn speed(self) -> u64 {
        match self {
            Irradiator::Reactor => 1,
            Irradiator::Beam => 4,
        }
    }
}

/// 一件照好的靶件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub product: Product,
    /// 目标产物，千分比。
    pub yield_permille: u32,
    /// 杂质，千分比；分离时按它扣产量。
    pub impurity_permille: u32,
}

/// 照 `time_ms` 之后靶件里有什么。
pub const fn irradiate(product: Product, by: Irradiator, time_ms: u64) -> Target {
    let effective = time_ms as u128 * by.speed() as u128;
    let build = product.build_ms() as u128;
    let yield_permille = (effective * 1000 / (effective + build)) as u32;
    // 照过三倍建立时间之后，每多一个建立时间加 100 千分比杂质。
    let over = effective.saturating_sub(3 * build);
    let impurity_permille = if over * 100 / build > 1000 {
        1000
    } else {
        (over * 100 / build) as u32
    };
    Target {
        product,
        yield_permille,
        impurity_permille,
    }
}
