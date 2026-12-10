float4 main(float2 UV : TEXCOORD0) : SV_Target
{
    return float4(UV, Nothing, 1.0);
}
