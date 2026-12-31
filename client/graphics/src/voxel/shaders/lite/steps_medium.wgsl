// 轻量画法的取样次数，标准档。两张表的名字和次序一致，有测试核对。
const LITE_SHADOW_TAPS = 6;     // 太阳影子每像素比几次，每次由采样器再混四格
const LITE_CLOUD_STEPS = 16;    // 云沿视线走几步
const LITE_CLOUD_SUN_STEPS = 2; // 云里每一步朝太阳再走几步
const LITE_ECHO_STEPS = 14;     // 水面在画面里找倒影走几步，0 只映天空
const LITE_WAVES = 6;           // 水面几层波
const LITE_STARS = 1;           // 有没有星星
