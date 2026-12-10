float4 main(float2 UV : TEXCOORD0) : SV_Target
{
    float2 P = UV * 6.0;
    float Wave = sin(P.x + Time) + sin(P.y + Time * 1.3) + sin((P.x + P.y) * 0.7 + Time * 0.8) + sin(length(P - 3.0) * 1.5 - Time * 2.0);
    float3 Color = 0.5 + 0.5 * cos(Wave * 1.2 + float3(0.0, 2.1, 4.2));
    return float4(Color * Params[0].rgb, Params[0].a);
}
