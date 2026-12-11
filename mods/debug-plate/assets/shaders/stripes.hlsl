float4 main(float2 UV : TEXCOORD0) : SV_Target
{
    float Stripe = step(0.5, frac((UV.x * Size.x + UV.y * Size.y) / 24.0 + Time * 0.5));
    return float4(lerp(float3(1.0, 0.78, 0.34), float3(0.08, 0.08, 0.08), Stripe), 1.0);
}
