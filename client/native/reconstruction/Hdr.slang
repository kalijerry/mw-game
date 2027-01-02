// 两个目标共用一次颜色转换。图像来自同一帧的线性扩展 RGB，无需经 CPU 搬运。
Texture2D<float4> scene : register(t0);
Texture2D<float4> composite : register(t1);
[shader("vertex")]
float4 cover(uint i : SV_VertexID) : SV_Position {
    return float4(i==1 ? 3. : -1.,i==2 ? 3. : -1.,0.,1.);
}
float4 pq(float3 c) {
    float3 wide = float3(dot(c,float3(.627404,.329283,.043313)),
                         dot(c,float3(.069097,.919540,.011363)),
                         dot(c,float3(.016391,.088013,.895596)));
    // BT.2100 PQ，scRGB (1,1,1) = 80 cd/m²，归一化峰值 10000 cd/m²。
    float3 p=pow(saturate(wide * .008),2610./16384.);
    float3 e=pow((3424./4096.+2413./128.*p)/(1.+2392./128.*p),2523./32.);
    return float4(e,1.);
}
struct Targets { float4 beforeUi:SV_Target0; float4 finalColor:SV_Target1; };
[shader("fragment")]
Targets encode(float4 position:SV_Position) {
    int3 p=int3(int2(position.xy),0);
    Targets t;
    t.beforeUi=pq(scene.Load(p).rgb);
    t.finalColor=pq(composite.Load(p).rgb);
    return t;
}
