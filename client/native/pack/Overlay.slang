#include "Common.slangh"
[[vk::binding(1)]] StructuredBuffer<uint> ui;
[[vk::binding(2)]] StructuredBuffer<uint> hand;
[[vk::binding(3)]] StructuredBuffer<uint> atlas;

float3 overlayRGB(float3 rgb) {
#ifdef MW_ADVANCED_OVERLAY
    if (frame[50].w>0.) return pow(max(0.,rgb),2.2)*2.5;
#endif
    return rgb;
}

struct Canvas {
    float4 pos : SV_Position;
    float2 uv : TEXCOORD0;
    float4 color : TEXCOORD1;
    nointerpolation uint3 rect : TEXCOORD2;
    nointerpolation float4 clip : TEXCOORD3;
    nointerpolation uint eye : TEXCOORD4;
};

[shader("vertex")]
Canvas widget(uint id : SV_VulkanVertexID, uint eye : SV_ViewID) {
    uint v = uint(frame[8].y) + ui[id] * 12;
    Canvas f; f.eye = eye;
    float2 p = asfloat(uint2(ui[v], ui[v+1]));
#ifdef MW_ADVANCED_OVERLAY
    f.pos = float4(p / frame[49].zw * 2. - 1., 0., 1.);
#else
    f.pos = float4(p / frame[8].zw * 2. - 1., 0., 1.);
#endif
    f.uv = asfloat(uint2(ui[v+2], ui[v+3]));
    f.color = unpack(ui[v+4]);
    f.rect = uint3(ui[v+5], ui[v+6], ui[v+7]);
    f.clip = asfloat(uint4(ui[v+8], ui[v+9], ui[v+10], ui[v+11]));
    return f;
}

float4 texel(uint3 rect, int2 xy) {
    uint2 p = uint2(clamp(xy, int2(0), int2(rect.yz) - 1));
    return unpack(atlas[rect.x + p.y * rect.y + p.x]);
}

[shader("fragment")]
float4 paint(Canvas f) : SV_Target {
    if (!covered(uint2(f.pos.xy), f.eye)) discard;
    if (any(f.pos.xy < f.clip.xy) || any(f.pos.xy >= f.clip.zw)) discard;
    float2 xy = f.uv * f.rect.yz - .5;
    int2 p = int2(floor(xy));
    float2 w = frac(xy);
    float4 a = lerp(texel(f.rect, p), texel(f.rect, p + int2(1,0)), w.x);
    float4 b = lerp(texel(f.rect, p + int2(0,1)), texel(f.rect, p + 1), w.x);
    float4 c = f.color * lerp(a, b, w.y);
    return float4(overlayRGB(c.rgb / max(c.a, 1./255.)), c.a);
}

struct Palm {
    nointerpolation uint eye : TEXCOORD3;
    float4 pos : SV_Position;
    float2 uv : TEXCOORD0;
    float light : TEXCOORD1;
    nointerpolation uint3 rect : TEXCOORD2;
};
[shader("vertex")]
Palm palm(uint id : SV_VulkanVertexID, uint eye : SV_ViewID) {
    uint i = id * 8;
    float3 p = asfloat(uint3(hand[i], hand[i+1], hand[i+2]));
    Palm f; f.eye = eye;
    float3 world = frame[0].xyz * p.x + frame[1].xyz * p.y - frame[2].xyz * p.z;
    f.pos = project(world, eye);
    f.pos.z = f.pos.w - .005;
    f.uv = asfloat(uint2(hand[i+4], hand[i+5]));
    f.light = asfloat(hand[i+3]);
    f.rect = uint3(hand[i+6], hand[i+7] & 65535, hand[i+7] >> 16);
    return f;
}

[shader("fragment")]
float4 handColor(Palm f) : SV_Target {
    if (!covered(uint2(f.pos.xy), f.eye)) discard;
    float4 c = texel(f.rect, int2(f.uv * f.rect.yz));
    if (c.a < .2) discard;
    return float4(overlayRGB(c.rgb * f.light), c.a);
}
