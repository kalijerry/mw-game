// 每帧只写一个颜色系数，方便验证扩展确实执行。没有自己的设备、队列或场景副本。
[[vk::binding(0)]] RWStructuredBuffer<float4> palette;
[shader("compute")]
[numthreads(1, 1, 1)]
void tint() {
    palette[0] = float4(1.32, .56, .71, 1.);
}
