#include "Frame.slangh"
[[vk::binding(1)]] Texture2DArray<float4> source;
[[vk::binding(2)]] Texture2DArray<float4> guide;
[[vk::binding(3)]] Texture2DArray<float4> direct;
[[vk::binding(4)]] Texture2DArray<float4> glossy;
[[vk::binding(5)]] Texture2DArray<float2> motion;
[[vk::binding(6)]] Texture2DArray<float4> stats;
[[vk::binding(7)]] Texture2DArray<float4> albedo;
[[vk::binding(8)]] Texture2DArray<float4> raw;
[[vk::binding(9)]] SamplerState linearClamp;
[[vk::binding(11)]] Texture2DArray<float4> pigment;
[[vk::binding(12)]] Texture2DArray<float4> glow;
[[vk::binding(13)]] Texture2DArray<float4> halo;
struct Screen { float4 position:SV_Position; nointerpolation uint eye:TEXCOORD0; };
[shader("vertex")]
Screen full(uint id:SV_VulkanVertexID,uint eye:SV_ViewID) {
    Screen v;
    v.position=float4(id==1 ? 3. : -1.,id==2 ? 3. : -1.,0.,1.);
    v.eye=eye;
    return v;
}
float3 tone(float3 c) {
    float3 film = saturate(c*(2.51*c+.03)/(c*(2.43*c+.59)+.14));
    if (frame[50].w>0.) {
        // 线性扩展色域，80 尼特为 1。普通白 200 尼特，肩部延伸到 1000 尼特。
        return film*2.5+10.*(1.-exp(-max(0.,c-1.)*.115));
    }
    return pow(film,1./2.2);
}
#include "Lens.slangh"
#include "Camera.slangh"
[shader("fragment")]
float4 present(Screen v):SV_Target {
    float2 uv=underwaterWarp(v.position.xy/scaleSize());
    int2 pixel=min(int2(frame[8].zw)-1,int2(uv*frame[8].zw));
    int4 at=int4(pixel,v.eye,0);
    if (!covered(pixel,v.eye)) return float4(0,0,0,1);
    float3 c=frame[13].z>0. ? source.Load(at).rgb :
        source.SampleLevel(linearClamp,float3(uv,v.eye),0.).rgb;
    if (frame[48].w==22.) return float4(c,1.);
    c=optics(c,uv);
    // 外部超分已经负责锐化。遮罩边界不跨孔洞取样。
    float sharp=frame[50].y>0. ? .34 : gradeStyle().x;
    if (cameraEnabled() && any(cameraStyle().xz>0.)) sharp=0.;
    if (sharp>0. && frame[51].w>=0. && frame[13].z==0. && frame[48].x>=1.) {
        float3 soft=0.;
        for (int j=0;j<4;j++) {
            float2 d=float2((j&1)==0 ? -1. : 1.,(j&2)==0 ? -1. : 1.);
            soft+=source.SampleLevel(linearClamp,float3(uv+d*.71/frame[8].zw,v.eye),0.).rgb;
        }
        c=max(0.,c+sharp*clamp(c-soft*.25,-.34*c,.34*c));
    }
    float strength=filterSettings().w*lensStyle().x;
    if (strength>0.) {
        float2 pos=uv*frame[8].zw;
        float2 nearUV=pos*.25/ceil(frame[8].zw*.25);
        float2 farUV=pos*(1./16.)/ceil(frame[8].zw/16.);
        float3 narrow=glow.SampleLevel(linearClamp,float3(nearUV,v.eye),0.).rgb;
        float3 broad=halo.SampleLevel(linearClamp,float3(farUV,v.eye),0.).rgb;
        c+=strength*(narrow*1.19+broad*(.83+.45*frame[6].z));
        c+=glare(uv,v.eye);
    }
    float exposure=frame[51].z*lerp(1.12,.64,smoothstep(-.08,.28,frame[5].y));
    c=grain(finish(c*exposure,uv),v.position.xy);
    uint mode=uint(frame[48].w);
    float4 g=guide.Load(at);
    if (mode==1) c=(any((pixel&15)==0)) ? float3(.1,.94,.84) : c*.55;
    if (mode==2) c=.5+.5*decodeN(g.xy);
    if (mode==3) c=albedo.Load(at).rgb;
    if (mode==4) c=float3(.5+motion.Load(at)*.06,.5);
    if (mode==5) c=direct.Load(at).www;
    if (mode==6) c=glossy.Load(at).www*.04;
    if (mode==7) c=float3(1.-stats.Load(at).w,stats.Load(at).z/24.,0.);
    if (mode==8) {
        float4 d=direct.Load(at), a=pigment.Load(at);
        c=tone((d.rgb*d.w+(g.z<=0. ? raw.Load(at).rgb : a.rgb*(raw.Load(at).rgb+a.w))+glossy.Load(at).rgb)*exposure);
    }
    if (mode==9) c=float3(saturate(luma(c)-.9)*10.,saturate(luma(c)*.8),exposure*.25);
    if (mode==10) c=frac(g.www*float3(.23,.41,.71));
    if (mode>=14 && mode<=19) c=pigment.Load(at).rgb;
    if (mode==11) c=pigment.Load(at).rgb;
    if (mode==20) c=glow.SampleLevel(linearClamp,float3(uv,v.eye),0.).rgb;
    if (mode==21) c=g.z<=0. ? 1.-direct.Load(at).www : float3(0.);
    if (mode==12) c=log2(1.+max(0.,g.z)) / 9.;
    return float4(c,1.);
}

[shader("vertex")]
Screen captureOnly(uint id:SV_VulkanVertexID) {
    Screen v;
    v.position=frame[50].x>0. ? float4(id==1 ? 3. : -1.,id==2 ? 3. : -1.,0.,1.) :
        float4(2.,2.,2.,1.);
    v.eye=0;
    return v;
}
[shader("fragment")]
float4 mirror(Screen v):SV_Target {
    return source.Load(int4(uint2(v.position.xy),v.eye,0));
}
