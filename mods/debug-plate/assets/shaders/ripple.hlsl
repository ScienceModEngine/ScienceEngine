float4 main(float2 UV : TEXCOORD0) : SV_Target
{
    float2 Pixel = UV * Size;
    float2 Center = lerp(Size * 0.5, Mouse, step(0.0, Mouse.x));
    float Distance = length(Pixel - Center);
    float Wave = 0.5 + 0.5 * sin(Distance * 0.08 - Time * 6.0);
    float Edge = smoothstep(0.0, 12.0, min(min(Pixel.x, Pixel.y), min(Size.x - Pixel.x, Size.y - Pixel.y)));
    float3 Color = lerp(float3(0.05, 0.08, 0.12), float3(0.36, 0.95, 0.6), Wave * exp(-Distance * 0.004));
    return float4(Color, 0.92 * Edge);
}
