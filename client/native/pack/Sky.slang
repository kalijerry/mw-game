#include "Common.slangh"
[[vk::binding(9)]] RWStructuredBuffer<uint> tableOut;
[[vk::binding(11)]] StructuredBuffer<uint> lighting;
[[vk::binding(12)]] StructuredBuffer<float4> lamps;

float3 skyAt(float3 ray) {
    return lerp(frame[4].rgb, frame[3].rgb, sqrt(saturate(ray.y)));
}
uint encode(float3 c) {
    uint3 v = uint3(round(saturate(c) * 255.));
    return v.r | (v.g << 8) | (v.b << 16);
}

[[vk::binding(13)]] StructuredBuffer<float4> palette;
[[vk::binding(14)]] StructuredBuffer<float4> horizon;
groupshared uint maskBits;
[shader("compute")]
[numthreads(32, 1, 1)]
void lightTiles(uint3 group : SV_GroupID, uint lane : SV_GroupIndex) {
    uint count = coverage[1], rows = max(1u, (count + 65534) / 65535);
    uint index = group.y * ((count + rows - 1) / rows) + group.x;
    if (index >= count) return;
    uint tile = coverage[4 + index] & 0x7fffffffu, eye = tile / coverage[3];
    uint offset = 4 + tile * 5;
    float2 origin = float2(corner(tile));
    if (lane == 0) maskBits = 0;
    if (lane < 4) {
        float2 xy = origin + float2(lane & 1, lane >> 1) * 16.;
        float3 ray = worldRay(xy, eye);
        float3 tint = lerp(horizon[0].rgb, float3(1.), smoothstep(0., .45, abs(ray.y)));
        tableOut[offset + 1 + lane] = encode(skyAt(ray) * palette[0].rgb * tint);
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane < uint(frame[13].w)) {
        float4 src = lamps[lane * 2];
        float3 p = eyePoint(src.xyz, eye);
        float4 t = frame[19 + eye * 4];
        float2 extent = (t.xz + t.yw) / frame[8].zw;
        float2 center = (origin + 8.) * extent - float2(t.x, t.w);
        float2 d = abs(float2(p.x, -p.y) - p.z * center);
        float2 limit = src.w * (1. + abs(center)) + (abs(p.z) + src.w) * 8. * extent;
        if (p.z + src.w > 0. && all(d <= limit)) InterlockedOr(maskBits, 1u << lane);
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0) {
        tableOut[offset] = maskBits;
        if (frame[14].x > 0.) InterlockedAdd(tableOut[eye], 1);
    }
}

struct Quad {
    float4 pos : SV_Position;
    nointerpolation uint eye : TEXCOORD0;
    float3 color : TEXCOORD1;
    nointerpolation uint partial : TEXCOORD2;
};

[shader("vertex")]
Quad skyVertex(uint id : SV_VulkanVertexID, uint k : SV_VulkanInstanceID, uint eye : SV_ViewID) {
    Quad f;
    uint start = eye == 0 ? 0 : coverage[0], end = eye == 0 ? coverage[0] : coverage[1];
    bool valid = start + k < end;
    uint entry = valid ? coverage[4 + start + k] : 0;
    uint tile = entry & 0x7fffffffu;
    f.partial = entry >> 31;
    uint c = id < 3 ? id : (id == 3 ? 1 : id == 4 ? 3 : 2);
    float2 pixel = float2(corner(tile)) + float2(c & 1, c >> 1) * 16.;
    f.pos = valid ? float4(pixel / frame[8].zw * 2. - 1., 1., 1.) : float4(2.,2.,2.,1.);
    f.eye = eye;
    f.color = valid ? unpack(lighting[5 + tile * 5 + c]).rgb : float3(0.);
    return f;
}

// 深度清成近端，只有有效像素写远深度，后续地形不能覆盖镜片外的黑区。
[shader("fragment")]
float4 sky(Quad f) : SV_Target {
    if (f.partial != 0 && !covered(uint2(f.pos.xy), f.eye)) discard;
    float sun = saturate(dot(worldRay(f.pos.xy, f.eye), frame[5].xyz));
    float disk = smoothstep(.99946, .99965, sun) + .32 * pow(sun, 96.);
    float3 c = f.color + float3(1.,.86,.6) * disk * (1. - frame[6].z);
    return float4(grade(lerp(c, frame[12].rgb, frame[11].w)), 1.);
}
