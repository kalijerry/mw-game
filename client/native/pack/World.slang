#ifndef MW_ADVANCED
#include "Common.slangh"
#endif
struct ObjectRow {
    float4 x, y, z;
    float4 bounds;
    uint4 mesh;
};
[[vk::binding(1)]] StructuredBuffer<ObjectRow> objects;
[[vk::binding(2)]] StructuredBuffer<uint> vertices;
[[vk::binding(3)]] RWStructuredBuffer<uint> solid;
[[vk::binding(4)]] RWStructuredBuffer<uint> glass;
[[vk::binding(5)]] RWStructuredBuffer<uint> sun;
[[vk::binding(6)]] RWStructuredBuffer<uint4> extra;

#ifdef MW_ADVANCED
[[vk::binding(35)]] RWStructuredBuffer<uint> roofs;
[[vk::binding(39)]] RWStructuredBuffer<uint> covers;
#endif
[[vk::binding(9)]] RWStructuredBuffer<uint> tableOut;
[[vk::binding(11)]] StructuredBuffer<uint> lighting;
[[vk::binding(12)]] StructuredBuffer<float4> lamps;

// 实例相对一个稳定原点。小幅移动和双眼偏移无须重发整张实例表。
float3 cameraShift() {
    return float3(frame[0].w, frame[1].w, frame[7].z);
}
bool inside(float4 b, uint eye) {
    float3 p = eyePoint(b.xyz, eye);
    float4 t = frame[19 + eye * 4];
    float4 sides = p.z * t + float4(p.x, -p.x, p.y, -p.y);
    return p.z + b.w > 0 && p.z - b.w < frame[2].w && all(sides > -b.w * sqrt(1. + t*t));
}
bool visible(float4 b) {
    return (coverage[0] > 0 && inside(b, 0)) ||
           (coverage[1] > coverage[0] && inside(b, 1));
}

[shader("compute")]
[numthreads(64, 1, 1)]
void classify(uint3 tid : SV_DispatchThreadID) {
    uint id = tid.x, i = id * 5;
    uint first = uint(frame[7].x), last = first + uint(frame[7].y);
    uint other = first + id;
    ObjectRow a = objects[id < first ? id : 0];
    ObjectRow b = objects[other < last ? other : 0];
    a.bounds.xyz += cameraShift();
    b.bounds.xyz += cameraShift();
    bool draw = id < first && visible(a.bounds);
    bool blend = other < last && visible(b.bounds);
    float3 p = abs(sunPosition(a.bounds.xyz));
#ifdef MW_ADVANCED
    bool source = keyDirection().y>.035;
#else
    bool source = frame[5].y>.035;
#endif
    bool cast = coverage[1] > 0 && id < first && frame[11].x > 0 && source &&
                max(p.x, p.y) < 1 + a.bounds.w / 32.;
    solid[i] = draw ? a.mesh.z : 0;
    solid[i+1] = draw ? 1 : 0;
    solid[i+2] = draw ? a.mesh.y : 0;
    solid[i+3] = 0;
    solid[i+4] = draw ? id : 0;
    sun[i] = cast ? a.mesh.z : 0;
    sun[i+1] = cast ? 1 : 0;
    sun[i+2] = cast ? a.mesh.y : 0;
    sun[i+3] = 0;
    sun[i+4] = cast ? id : 0;
#ifdef MW_ADVANCED
    float3 rainClip = abs(rainPosition(a.bounds.xyz));
    bool roof = coverage[1]>0 && id<first && max(frame[6].y,frame[15].w)>.001 &&
                max(rainClip.x,rainClip.y)<1.+a.bounds.w*.035;
    roofs[i] = roof ? a.mesh.z : 0;
    roofs[i+1] = roof ? 1 : 0;
    roofs[i+2] = roof ? a.mesh.y : 0;
    roofs[i+3] = 0;
    roofs[i+4] = roof ? id : 0;
    float3 paneClip = abs(rainPosition(b.bounds.xyz));
    bool cover = coverage[1]>0 && other<last && max(frame[6].y,frame[15].w)>.001 &&
                 max(paneClip.x,paneClip.y)<1.+b.bounds.w*.035;
    covers[i] = cover ? b.mesh.z : 0;
    covers[i+1] = cover ? 1 : 0;
    covers[i+2] = cover ? b.mesh.y : 0;
    covers[i+3] = 0;
    covers[i+4] = cover ? other : 0;
#endif
    glass[i] = blend ? b.mesh.z : 0;
    glass[i+1] = blend ? 1 : 0;
    glass[i+2] = blend ? b.mesh.y : 0;
    glass[i+3] = 0;
    glass[i+4] = blend ? other : 0;
    if (id == 0) {
        uint active = coverage[1], rows = max(1u, (active + 65534) / 65535);
        extra[0] = uint4(uint(frame[8].x), active > 0 ? 1 : 0, 0, 0);
        extra[1] = uint4(uint(frame[8].y), active > 0 ? 1 : 0, 0, 0);
        extra[2] = uint4((active + rows - 1) / rows, rows, 1, 0);
        extra[3] = uint4(6, coverage[2], 0, 0);
#ifdef MW_ADVANCED
        // 关闭降噪时没有时域滤波工作组，保留直接合成与可选抗锯齿。
        uint steps = abs(frame[51].w)==1. ? (active + rows - 1) / rows : 0;
        extra[4] = uint4(steps, rows, 1, 0);
        bool glow = filterSettings().w*lensStyle().x>0.;
        extra[5] = uint4(glow ? (active + rows - 1) / rows : 0, rows, 1, 0);
        bool rain = active>0 && frame[15].w>.001 && frame[11].w==0. && frame[48].x>0. && waterStyle().w>0.;
        uint drops=rain ? rainCount() : 0;
        if (active>0 && suspended()) drops=suspendedCount();
        extra[6] = uint4(6,drops,0,0);
        bool fog = filterSettings().x>=1. && airStyle().z>0.;
        extra[7] = uint4(fog ? (active+rows-1)/rows : 0,rows,1,0);
#endif
        // 分块着色只写活跃项。前四个字保留给可选的 GPU 计数回读。
        tableOut[0] = 0; tableOut[1] = 0; tableOut[2] = first; tableOut[3] = last - first;
    }
}

float3 normalOf(uint code) {
    if (code < 6) {
        float s = (code & 1) == 0 ? 1. : -1.;
        return code < 2 ? float3(s,0,0) : code < 4 ? float3(0,s,0) : float3(0,0,s);
    }
    if (code < 8 || code >= 248) return float3(0,1,0);
    uint n = code - 8;
    float angle = float(n % 30) * .20943951;
    float rise = ((float(n / 30) + .5) / 8. - .5) * 3.14159265;
    return float3(cos(angle) * cos(rise), sin(rise), sin(angle) * cos(rise));
}

struct Pixel {
    float4 clip : SV_Position;
    float2 uv : TEXCOORD0;
    float3 pos : TEXCOORD1;
    float3 n : TEXCOORD2;
    float3 light : TEXCOORD3;
    nointerpolation uint2 info : TEXCOORD4;
    nointerpolation uint eye : TEXCOORD5;
};

[shader("vertex")]
Pixel terrain(uint id : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID, uint eye : SV_ViewID) {
    ObjectRow o = objects[instance];
    uint v = o.mesh.x + id * 5;
    float3 local = asfloat(uint3(vertices[v], vertices[v+1], vertices[v+2]));
    uint packed = vertices[v+3], tint = vertices[v+4], flags = packed >> 26;
    float3 n = normalOf(packed & 255);
    float4 p = float4(local, 1);
    Pixel f;
    f.pos = float3(dot(p,o.x), dot(p,o.y), dot(p,o.z)) + cameraShift();
    f.eye = eye;
    f.clip = project(f.pos, eye);
    f.n = float3(dot(n,o.x.xyz), dot(n,o.y.xyz), dot(n,o.z.xyz));
    f.uv = (flags & 6) == 2 ? local.xz :
           float2((packed >> 8) & 255, (packed >> 16) & 255) * ((flags & 8) != 0 ? .03125 : 1.);
    f.light = float3((tint >> 16) & 255, tint >> 24, (packed >> 24) & 3) / float3(255,255,3);
    f.info = uint2(tint & 65535, flags);
    if ((o.mesh.w & 0x80000000u) != 0) {
        f.info.x = o.mesh.w;
        f.n = normalize(f.n);
    } else if ((o.mesh.w & 0x40000000u) != 0) {
        f.light.xy = float2(o.mesh.w & 255, (o.mesh.w >> 8) & 255) / 255.;
    }
    return f;
}

struct SunPixel {
    float4 clip : SV_Position;
    float2 uv : TEXCOORD0;
    nointerpolation uint tile : TEXCOORD1;
};
[shader("vertex")]
SunPixel caster(uint id : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
    Pixel f = terrain(id, instance, 0);
    SunPixel s;
    s.clip = float4(sunPosition(f.pos), 1);
    s.uv = f.uv;
    s.tile = f.info.x;
    return s;
}

[[vk::binding(7)]] StructuredBuffer<uint> tiles;
[[vk::binding(8)]] Texture2D<float> shadow;

uint address(uint t) {
    return (t < uint(frame[7].w) ? t : 0) * 8;
}
uint offsetAt(float2 uv, uint side) {
    uint2 p = min(uint2(frac(uv) * side), side - 1);
    return p.x + p.y * side;
}

[shader("fragment")]
void cutout(SunPixel s) {
    if ((s.tile & 0x80000000u) != 0) return;
    uint slot = address(s.tile);
    uint pixel = offsetAt(s.uv, tiles[slot + 1]);
    if ((tiles[tiles[slot] + pixel] >> 24) < 128) discard;
}

float sunLight(float3 p, float3 n) {
    float diffuse = saturate(dot(n, frame[5].xyz));
    if (diffuse <= 0. || frame[5].y <= .035 || frame[11].x <= 0) return diffuse;
    float3 uvz = sunPosition(p + n * .045);
    float reach = max(abs(uvz.x), abs(uvz.y));
    if (reach >= 1. || uvz.z < 0. || uvz.z > 1.) return diffuse;
    int2 texel = int2((uvz.xy * .5 + .5) * 768.);
    float depth = shadow.Load(int3(min(texel, 767), 0));
    if (uvz.z - .00055 > depth) diffuse *= smoothstep(.85, 1., reach);
    return diffuse;
}

float4 surface(Pixel f, bool blend) {
    uint2 screen = uint2(f.clip.xy);
    // 天空已经把隐藏区深度保留在零。透明层允许等深，只有近裁面相等时再查位图。
    if (blend && f.clip.z <= 0. && !covered(screen, f.eye)) discard;
    if ((f.info.x & 0x80000000u) != 0) {
        float3 solidColor = unpack(f.info.x).bgr;
        float light = (f.info.x & (1u << 24)) != 0 ? 1. :
                      (.35 + .65 * frame[3].w) * (.79 + .19 * f.n.y);
        return float4(grade(solidColor * light), 1.);
    }
    uint slot = address(f.info.x);
    uint pixel = offsetAt(f.uv, tiles[slot + 1]);
    float4 color = unpack(tiles[tiles[slot] + pixel]);
    bool liquid = (f.info.y & 6) == 2;
    if (color.a < (blend ? .005 : .5) && !liquid) discard;
    uint material = tiles[slot + 2], normals = tiles[slot + 3];
    uint mapWidth = tiles[slot + 4] >> 16, detailWidth = tiles[slot + 5] >> 16;
    float4 m = material != 0 ? unpack(tiles[material + offsetAt(f.uv, max(1u, mapWidth))]) :
               float4(.90, 0, 0, .5);
    float3 n = f.n;
    float cavity = 1.;
    float soak = 0.;
    if (normals != 0) {
        float4 detail = unpack(tiles[normals + offsetAt(f.uv, max(1u, detailWidth))]);
        float3 tangent = abs(n.y) > .9 ? float3(1,0,0) : normalize(cross(float3(0,1,0), n));
        float2 xy = (detail.xy * 255. - 128.) / 127.;
        float nz = sqrt(max(.001, 1. - dot(xy, xy)));
        n = normalize(n * nz + tangent * xy.x + cross(n, tangent) * xy.y);
        cavity = detail.w;
        if ((uint(round(detail.z * 255.)) & 8u) != 0) {
            soak = m.y;
            m.y = 0.;
        }
    }
    float wet = frame[6].y * f.light.y;
    bool hurt = (f.info.y & 19u) == 16u;
    float ao = (1. - .59 * (hurt ? 0. : f.light.z)) * (.87 + .26 * m.w) * (.25 + .75 * cavity);
    float day = frame[3].w;
    float sun = sunLight(f.pos, n) * day * (1. - frame[6].z);
    float block = max(f.light.x, saturate(1. - length(f.pos) / 9.) * frame[12].w);
    float ambient = .13 + f.light.y * day * (.52 + .16 * n.y);
    float3 lit = ambient + block * float3(.70,.57,.43) + sun * f.light.y * .36;
    uint bits = lighting[4 + tileAt(screen, f.eye) * 5];
    while (bits != 0) {
        uint i = firstbitlow(bits);
        float4 src = lamps[2 * i];
        float reach = saturate(1. - length(f.pos - src.xyz) / src.w);
        lit += lamps[2 * i + 1].rgb * (.30 * reach * reach);
        bits &= bits - 1;
    }
    float emission = m.z * m.z * 64.;
    float3 base = color.rgb * (1 - wet * (.13 + .14 * soak));
    if (hurt) base = lerp(base, float3(1., .07, .02), .2 + .45 * f.light.z);
    float3 rgb = base * max(lit * ao, (f.info.y & 4) != 0 ? 1. : .06) + base * emission;
    float3 toEye = normalize(-f.pos);
    float gloss = max(1. - m.x, wet * (.68 - .35 * soak));
    float spec = saturate(dot(n, normalize(toEye + frame[5].xyz)));
    rgb += lerp(float3(1.), base, m.y) * (.08 + .48 * gloss) * sun * pow(spec, 8 + 56 * gloss);
    if (liquid) {
        float fresnel = pow(1. - abs(dot(toEye, n)), 3.);
        rgb = lerp(float3(.12,.42,.58) * (.4 + .6 * day), frame[4].rgb, .18 + fresnel * .72);
        color.a = .53 + .34 * fresnel;
    }
    float fog = smoothstep(frame[4].w, frame[5].w, length(f.pos));
    return float4(grade(lerp(rgb, frame[12].rgb, fog)), blend ? color.a : 1.);
}

[shader("fragment")]
float4 shade(Pixel f) : SV_Target { return surface(f, false); }
[shader("fragment")]
[earlydepthstencil]
float4 water(Pixel f) : SV_Target { return surface(f, true); }
