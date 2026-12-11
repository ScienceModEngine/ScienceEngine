float4 main(float2 UV : TEXCOORD0) : SV_Target
{
    float2 Pixel = ScreenUV(UV);
    float Shift = 0.002 * Params[0].x;
    float3 Color;
    Color.r = Scene.Sample(Smooth, Pixel + float2(Shift, 0.0)).r;
    Color.g = Scene.Sample(Smooth, Pixel).g;
    Color.b = Scene.Sample(Smooth, Pixel - float2(Shift, 0.0)).b;
    float Lines = 0.82 + 0.18 * sin(Pixel.y * View.y * 1.5708);
    float2 Centered = UV - 0.5;
    float Vignette = saturate(1.0 - dot(Centered, Centered) * 1.6);
    return float4(Color * Lines * Vignette, 1.0);
}
