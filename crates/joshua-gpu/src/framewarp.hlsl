// framewarp.hlsl - late camera reprojection for the presented picture and XeSS frame generation (crate::framewarp).
//
// One source compiled for each pass:
//   MODE_COLOR  vs_main + ps_color: draws the scene (the picture before the interface planes) rotated from the
//               camera it was rendered with to the predicted one, into a texture of the same format.
//   MODE_DEPTH  cs_depth: moves the depth buffer to the predicted camera for XeFG.
//   MODE_MV     cs_mv: recomputes the motion vectors between the warped frames (this one and the one before) for
//               XeFG; MV_VEC4 for four-channel vector textures, else two channels.
//
// A (rows row0..row2) is the rotation from a ray of the predicted (target) camera to the rendered (source)
// camera, both in camera space: r_s = r_t * A. prevA is the same rotation for the frame before. Rays and
// projections follow the title's camera: looking down -Z, x right, y up; proj.x = 1/(tan(fov/2)*aspect),
// proj.y = 1/tan(fov/2). The projection's depth terms are proj.z = a and proj.w = b with clip.z = a*cam.z + b
// and clip.w = -cam.z (so depth = clip.z / clip.w; the title's inverted or not, as its own projection is).
// 'size' is the target size of the pass.

cbuffer Params : register(b0)
{
    float4 row0;
    float4 row1;
    float4 row2;
    float4 proj;
    uint2 size;
    uint2 padParams;
};

cbuffer Extra : register(b1)
{
    float4 prow0;
    float4 prow1;
    float4 prow2;
    float vscaleX;
    float vscaleY;
    uint2 padExtra;
};

SamplerState clampLinear : register(s0);
SamplerState clampPoint : register(s1);

float3 ray_from_uv(float2 uv)
{
    float2 ndc = float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    return float3(ndc.x / proj.x, ndc.y / proj.y, -1.0);
}

float2 project_ray(float3 r)
{
    if (r.z >= -1e-4)
    {
        return float2(-10.0, -10.0);
    }
    float invw = -1.0 / r.z;
    float2 ndc = float2(r.x * proj.x, r.y * proj.y) * invw;
    return float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}

// Row vector times the 3x3 rotation whose rows are a0..a2.
float3 rotate_row(float3 v, float4 a0, float4 a1, float4 a2)
{
    return float3(
        dot(v, float3(a0.x, a1.x, a2.x)),
        dot(v, float3(a0.y, a1.y, a2.y)),
        dot(v, float3(a0.z, a1.z, a2.z)));
}

// Row vector times the transpose of the rotation whose rows are a0..a2.
float3 rotate_row_transpose(float3 v, float4 a0, float4 a1, float4 a2)
{
    return float3(dot(a0.xyz, v), dot(a1.xyz, v), dot(a2.xyz, v));
}

#ifdef MODE_COLOR
Texture2D<float4> scene : register(t0);

struct Corner
{
    float4 at : SV_Position;
};

Corner vs_main(uint i : SV_VertexID)
{
    Corner c;
    float2 uv = float2(float(i & 1), float(i >> 1)) * 2.0;
    c.at = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    return c;
}

float4 ps_color(Corner c) : SV_Target
{
    float2 uv = c.at.xy / float2(size);
    float3 r_s = rotate_row(ray_from_uv(uv), row0, row1, row2);
    float2 uv_s = clamp(project_ray(r_s), 0.0, 1.0);
    return scene.SampleLevel(clampLinear, uv_s, 0);
}
#endif

#ifdef MODE_DEPTH
Texture2D<float> depthIn : register(t0);
RWTexture2D<float> depthOut : register(u0);

[numthreads(8, 8, 1)]
void cs_depth(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= size.x || id.y >= size.y)
    {
        return;
    }
    float2 uv_t = (float2(id.xy) + 0.5) / float2(size);
    float2 uv_s = clamp(project_ray(rotate_row(ray_from_uv(uv_t), row0, row1, row2)), 0.0, 1.0);
    float d_s = depthIn.SampleLevel(clampPoint, uv_s, 0);
    float2 ndc_s = float2(uv_s.x * 2.0 - 1.0, 1.0 - uv_s.y * 2.0);
    // Source camera-space position of the sampled depth: clip = [ndc, d, 1], clip -> camera.
    float w = (d_s + proj.z) / proj.w;
    float invw = 1.0 / (abs(w) > 1e-9 ? w : (w < 0.0 ? -1e-9 : 1e-9));
    float3 cam_s = float3(ndc_s.x / proj.x * invw, ndc_s.y / proj.y * invw, -invw);
    // Target camera-space position, then target clip depth.
    float3 cam_t = rotate_row_transpose(cam_s, row0, row1, row2);
    float clip_z = proj.z * cam_t.z + proj.w;
    float clip_w = -cam_t.z;
    depthOut[id.xy] = clip_z / (abs(clip_w) > 1e-9 ? clip_w : 1e-9);
}
#endif

#ifdef MODE_MV
#if MV_VEC4
Texture2D<float4> mvIn : register(t0);
RWTexture2D<float4> mvOut : register(u0);
#define MV_XY(v) ((v).xy)
#define MV_MAKE(v) float4((v), 0.0, 0.0)
#else
Texture2D<float2> mvIn : register(t0);
RWTexture2D<float2> mvOut : register(u0);
#define MV_XY(v) (v)
#define MV_MAKE(v) (v)
#endif

[numthreads(8, 8, 1)]
void cs_mv(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= size.x || id.y >= size.y)
    {
        return;
    }
    float2 px = float2(size);
    float2 uv_t = (float2(id.xy) + 0.5) / px;
    float3 r_s = rotate_row(ray_from_uv(uv_t), row0, row1, row2);
    float2 uv_s = clamp(project_ray(r_s), 0.0, 1.0);
    float2 raw = MV_XY(mvIn.SampleLevel(clampLinear, uv_s, 0));
    float2 mv_px = raw * float2(vscaleX, vscaleY);
    // Where the source pixel came from in the frame before, clamped to that frame.
    float2 uv_prev_source = clamp(uv_s + mv_px / px, 0.0, 1.0);
    float3 r_s_prev = ray_from_uv(uv_prev_source);
    // The frame before was warped with prevA: a source ray of its camera maps to its target ray by prevA^T.
    float3 r_t_prev = rotate_row_transpose(r_s_prev, prow0, prow1, prow2);
    float2 uv_t_prev = project_ray(r_t_prev);
    float2 out_px = (uv_t_prev - uv_t) * px;
    float2 raw_out = float2(
        abs(vscaleX) > 1e-8 ? out_px.x / vscaleX : 0.0,
        abs(vscaleY) > 1e-8 ? out_px.y / vscaleY : 0.0);
    mvOut[id.xy] = MV_MAKE(raw_out);
}
#endif
