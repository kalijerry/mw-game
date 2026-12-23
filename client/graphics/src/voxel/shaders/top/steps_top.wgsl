// 各种取样次数，最高档。`steps_high.wgsl` 是高档的，名字和类型要一样：画法共用，只有次数不同。
const CLOUD_STEPS = 56;      // 云图里一条视线走几步
const CLOUD_SUN_STEPS = 5;   // 云里每个亮处朝太阳走几步
const CLOUD_SUN_GROW = 2.;   // 每一步是前一步的几倍
const CLOUD_DRIFTS = true;   // 每帧把起点再错开一点。步数少时一错就是一大截，云会逐帧跳，低一级的档不错
const AIR_STEPS = 24;        // 雾和光束
const SUN_SEARCH = 12;       // 太阳影子：估计离遮挡物多远
const SUN_TAPS = 16;         // 太阳影子：柔化边缘
const CONTACT_SLICES = 2;    // 墙角的暗处：看几个方向
const CONTACT_STEPS = 4;     // 每个方向看几步
const SEEK_STEPS = 36;       // 在画面里找地面和金属的倒影
const SOAKED_RAYS = 2.;      // 湿透的地面一个像素找几条，取平均
const ECHO_STEPS = 40;       // 在画面里找水面的倒影
const TAPS_WAVE = 8;         // 水面的波纹
const PLANAR_STEPS = 8.;     // 在倒影画面里对准波面
const GLASS_STEPS = 48;      // 在画面里找玻璃的倒影
const ICE_STEPS = 96;        // 在画面里找冰的倒影
const GROUND_GLOW = 0.;    // 没有光追时补多少地面反上来的光，0 不补
