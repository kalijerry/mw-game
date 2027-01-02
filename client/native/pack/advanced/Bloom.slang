#include "Frame.slangh"
[[vk::binding(1)]] Texture2DArray<float4> source;
[[vk::binding(2)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> destination;
[[vk::binding(3)]] SamplerState linearClamp;
[[vk::binding(4)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> distant;

groupshared float4 localLight[16];
// 同一批可见像素提取 1/4 和 1/16 两级高光。边缘和带孔分块按可见样本数归一化。
[shader("compute")]
[numthreads(4,4,1)]
void highlights(uint3 group:SV_GroupID,uint3 lane:SV_GroupThreadID,uint i:SV_GroupIndex) {
    uint3 at;
    bool valid=tilePixel(group,lane*4,at);
    float3 sum=0.;
    float n=0.;
    if (valid) {
        for (int y=0;y<4;y++) for (int x=0;x<4;x++) {
            int2 p=int2(at.xy)+int2(x,y);
            if (!validPixel(p,at.z)) continue;
            float3 light=source.Load(int4(p,at.z,0)).rgb;
            float brightness=lerp(luma(light),max(light.x,max(light.y,light.z)),.53);
            float weight=smoothstep(.67,1.53,brightness)*saturate(1.-.51/max(.51,brightness));
            sum+=light*weight/(1.+.027*brightness);
            n+=1.;
        }
        destination[uint3(at.xy/4,at.z)]=float4(sum,n)/16.;
    }
    localLight[i]=float4(sum,n);
    GroupMemoryBarrierWithGroupSync();
    if (i==0 && valid) {
        float4 total=0.;
        for (int k=0;k<16;k++) total+=localLight[k];
        distant[uint3(at.xy/16,at.z)]=total/256.;
    }
}
[shader("compute")]
[numthreads(4,4,1)]
void radial(uint3 group:SV_GroupID,uint3 lane:SV_GroupThreadID) {
    uint3 at;
    if (!tilePixel(group,lane*4,at)) return;
    uint3 p=uint3(at.xy/4,at.z);
    float2 dp=1./ceil(frame[8].zw*.25);
    float4 seed=source.Load(int4(p,0));
    if (seed.w==0.) return;
    float4 sum=seed*1.63;
    for (int k=0;k<16;k++) {
        float theta=2.399963*k;
        float2 offset=float2(cos(theta),sin(theta))*(.78+.31*k);
        sum+=source.SampleLevel(linearClamp,float3((float2(p.xy)+.5+offset)*dp,p.z),0.)/(1.+.018*k*k);
    }
    destination[p]=float4(sum.rgb/max(.28,sum.w),1.);
}
[shader("compute")]
[numthreads(1,1,1)]
void diffuseGlow(uint3 group:SV_GroupID) {
    uint3 at;
    if (!tilePixel(group,uint3(0),at)) return;
    uint3 p=uint3(at.xy/16,at.z);
    float2 dp=1./ceil(frame[8].zw/16.);
    float4 sum=0.;
    for (int y=-3;y<=3;y++) for (int x=-3;x<=3;x++) {
        float weight=exp2(-.34*float(x*x+y*y));
        float2 uv=(float2(p.xy)+.5+float2(x,y)*1.27)*dp;
        sum+=source.SampleLevel(linearClamp,float3(uv,p.z),0.)*weight;
    }
    destination[p]=float4(sum.rgb/max(.54,sum.w),1.);
}
struct Pair { float4 a:SV_Target0; float4 b:SV_Target1; };
[shader("fragment")]
Pair clearGlow() { return (Pair)0; }
