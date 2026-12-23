// 标准档的取样次数，各项是什么见 `steps_top.wgsl`。0 是整项不做。
// 云里朝太阳看的总距离要和最高档差不多，步数少了就把每步的倍数加大。
const CLOUD_STEPS = 20;
const CLOUD_SUN_STEPS = 4;
const CLOUD_SUN_GROW = 2.73;
const AIR_STEPS = 8;
const SUN_SEARCH = 4;
const SUN_TAPS = 4;
const CONTACT_SLICES = 0;
const CONTACT_STEPS = 0;
const SEEK_STEPS = 0;
const SOAKED_RAYS = 1.;
const ECHO_STEPS = 0;
const TAPS_WAVE = 2;
const PLANAR_STEPS = 2.;
const GLASS_STEPS = 0;
const ICE_STEPS = 0;
const GROUND_GLOW = 1.4;
