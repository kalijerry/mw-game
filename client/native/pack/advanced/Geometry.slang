#include "Frame.slangh"
#define MW_ADVANCED
#include "../World.slang"
#include "Relief.slangh"

[[vk::binding(15)]] StructuredBuffer<ObjectRow> priorObjects;
struct Varying {
    Pixel surface;
    float3 previous : TEXCOORD6;
};
[shader("vertex")]
Varying materialVertex(uint id:SV_VulkanVertexID, uint instance:SV_VulkanInstanceID, uint eye:SV_ViewID) {
    Varying v;
    v.surface = terrain(id,instance,eye);
    bool foliage=(v.surface.info.y&3u)==1u;
    float3 rest=v.surface.pos;
    if (foliage) {
        v.surface.pos+=movingLeaves(rest,v.surface.light.y,frame[6].x);
        v.surface.clip=project(v.surface.pos,eye);
    }
    v.surface.clip.xy -= 2.*jitter() / frame[8].zw * v.surface.clip.w;
    ObjectRow old = priorObjects[instance];
    uint i = objects[instance].mesh.x + id*5;
    float4 p = float4(asfloat(uint3(vertices[i],vertices[i+1],vertices[i+2])),1.);
    v.previous = float3(dot(old.x,p),dot(old.y,p),dot(old.z,p)) + shift(24);
    if (foliage) v.previous+=movingLeaves(rest,v.surface.light.y,frame[30].x);
    return v;
}

struct GBuffer {
    float4 albedo : SV_Target0;
    float4 surface : SV_Target1;
    float4 illumination : SV_Target2;
    float4 reprojection : SV_Target3;
};
[shader("fragment")]
GBuffer material(Varying v) {
    Pixel f = v.surface;
    uint flags = f.info.y, tile = f.info.x;
    bool flat = (tile & 0x80000000u) != 0;
    uint h = address(tile);
    float3 n=normalize(f.n);
    TexelFrame basis=texels(f,n,tiles[h+1]);
    bool foliage=(flags&1u)!=0;
    float4 c=flat ? float4(unpack(tile).bgr,1.) : texel(h,f.uv);
    if (c.a<.5) discard;
    if (!flat) {
        if (!foliage && frame[48].x>=3. && materialStyle().z>0.) {
            float amount=materialStyle().z*(1.-smoothstep(4.,10.,length(f.pos)))*
                         (1.-smoothstep(.26,.91,basis.footprint));
            if (amount>.001) {
                f.uv=displaced(h,f.uv,basis,amount);
                c=texel(h,f.uv);
            }
        }
        c.rgb=minified(h,f.uv,c.rgb,basis);
    }
    float4 m = float4(.88,0,0,.5);
    float cavity = 1., absorb = 0.;
    if (!flat && tiles[h+2]!=0)
        m = unpack(tiles[tiles[h+2]+offsetAt(f.uv,max(1u,tiles[h+4]>>16))]);
    if (!flat && tiles[h+3]!=0) {
        float4 d = unpack(tiles[tiles[h+3]+offsetAt(f.uv,max(1u,tiles[h+5]>>16))]);
        float2 slope = (d.xy*255.-128.)/127.;
        float layer=materialStyle().y*(1.-smoothstep(.64,2.1,basis.footprint));
        n=bumpNormal(n,basis,slope*layer);
        cavity = d.w;
        if ((uint(round(d.z*255.))&8u)!=0) { absorb=m.y; m.y=0.; }
    } else if (!flat && !foliage)
        n=bumpNormal(n,basis,engraving(h,f.uv,basis.footprint));
    bool hurt = !flat && (flags&19u)==16u;
    if (hurt) c.rgb = lerp(c.rgb,float3(1.,.07,.02),.2+.45*f.light.z);
    float ao = flat ? 1. : (1.-.54*(hurt ? 0. : f.light.z))*(.8+.4*m.w)*(.36+.64*cavity);
    float3 old = oldPixel(v.previous,f.eye,false);
    float emission = flat ? ((tile & (1u<<24))!=0 ? 1. : 0.) : m.z*m.z*28. + ((flags&4u)!=0 ? 1. : 0.);
    GBuffer g;
    g.albedo = float4(linearize(c.rgb),ao);
    float type = foliage ? -1. : (absorb>0. ? -2.-absorb : m.y);
    g.surface=float4(encodeN(n),max(.055,m.x),type);
    g.illumination = float4(flat ? float2(0,1) : f.light.xy,emission,eyePoint(f.pos,f.eye).z);
    g.reprojection = float4(old.xy-f.clip.xy-jitter(),old.z,float(tile & 2047u));
    return g;
}

// 水面有独立深度附件。用反向深度把近裁面移到亚毫米，透过水面仍按原投影检查实体。
// 近距离出水时网格可以穿过常规近裁面，远处透明层仍保留浮点精度。
[shader("vertex")]
Pixel paneVertex(uint id:SV_VulkanVertexID, uint instance:SV_VulkanInstanceID, uint eye:SV_ViewID) {
    Pixel f=terrain(id,instance,eye);
    f.clip.xy-=2.*jitter()/frame[8].zw*f.clip.w;
    f.clip.z=.00024;
    return f;
}
[[vk::binding(16)]] Texture2DArray<float> opaqueZ;
struct Film { float4 normal : SV_Target0; float4 tint : SV_Target1; };
[shader("fragment")]
Film transparent(Pixel f) {
    float z=eyePoint(f.pos,f.eye).z;
    float far=frame[2].w;
    float depth=(z-.035)*far/((far-.035)*max(z,.00024));
    float solidZ=opaqueZ.Load(int4(uint2(f.clip.xy),f.eye,0));
    if (z<=0. || z>far || solidZ<=0. || depth>solidZ) discard;
    bool waterFace = (f.info.y & 6u) == 2;
    uint tile = f.info.x, h = address(tile);
    float4 c = (tile&0x80000000u)!=0 ? float4(unpack(tile).bgr,1.) :
        unpack(tiles[tiles[h]+offsetAt(f.uv,tiles[h+1])]);
    if (!waterFace && c.a < .005) discard;
    Film a;
    a.normal = float4(encodeN(normalize(f.n)),waterFace ? -1. : max(.01,c.a),z);
    a.tint = float4(linearize(c.rgb),f.light.y);
    return a;
}
