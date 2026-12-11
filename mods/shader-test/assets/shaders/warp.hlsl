float4 main(float2 UV : TEXCOORD0) : SV_Target
{
    float2 Wobble = float2(sin(UV.y * 12.0 + Time * 3.0), cos(UV.x * 10.0 + Time * 2.0)) * 0.03;
    float4 Color = Image0.Sample(Sharp, saturate(UV + Wobble));
    float Glow = 0.5 + 0.5 * sin(Time * 2.0);
    return float4(Color.rgb + float3(0.0, 0.25, 0.1) * Glow * Color.a, Color.a);
}
