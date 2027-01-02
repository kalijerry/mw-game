// 间接派发可以为零。用附件 loadOp 清零输出，不对未覆盖像素启动计算线程。
[shader("vertex")]
float4 clipped():SV_Position { return float4(2.,2.,2.,1.); }
struct ClearValues {
    float4 a:SV_Target0;
    float4 b:SV_Target1;
    float4 c:SV_Target2;
    float4 d:SV_Target3;
};
[shader("fragment")]
ClearValues clearTargets() { return (ClearValues)0; }
