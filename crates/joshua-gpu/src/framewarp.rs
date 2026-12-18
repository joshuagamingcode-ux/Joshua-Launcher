//! Experimental late camera reprojection ("Frame Warp"): a frame is turned, just before it is shown, to the
//! camera the next frame is predicted to have, so turning the view (right stick or mouse) shows up sooner.
//!
//! This is not NVIDIA's Reflex 2 code, nor does it use any NVIDIA runtime. The title's camera record gives the
//! camera of each frame ([`crate::dlssfg`]); the turn from the frame before to this one is taken as the angular
//! velocity and extrapolated one frame (damped and clamped) to predict the next camera. The scene (the picture
//! before the interface planes) is reprojected by that pure rotation; the interface planes are then drawn over
//! it unchanged, so the HUD stays put. A pure rotation needs no depth buffer for the picture itself.
//!
//! With XeSS frame generation running (`crate::xefg`), the real frame is warped before it is given to XeFG and
//! the rest of XeFG's inputs are made to describe the same warped frame: its camera is the predicted one, the
//! depth buffer is moved to it, and the motion vectors are recomputed between the warped frame and the warped
//! frame before (the previous frame's rotation is kept for that). Generated pictures then interpolate between
//! warped real frames and inherit the earlier camera. Without XeFG (frame generation off) the warped picture is
//! copied to the back buffer directly.
//!
//! Off by default (`LARP_FRAME_WARP=1` or the F10 menu's `frame_warp` row). It stays off while a frame generator
//! other than XeFG runs (DLSS-G, FSR FG, MVFG, Streamline), and it needs the title's interface as planes of
//! their own (the base plane is the scene, the interface is drawn over it); without them the warp would move
//! the HUD too and is skipped.
//!
//! What it does is hide part of the camera's turn latency, not the latency of a click, a button or the game
//! tick; the rest of the frame still comes from the same game frame.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::host::transition;

const SOURCE: &str = include_str!("framewarp.hlsl");

/// Descriptors in one table: t0 (source) and u0 (destination).
const TABLE: u32 = 4;
/// Tables in our heap, used as a ring: each lasts until its list has run.
const TABLES: u32 = 64;
/// Constants of the main block (`Params`, b0): 20 values.
const PARAMS: u32 = 20;
/// Constants of the extra block (`Extra`, b1): 16 values.
const EXTRA: u32 = 16;

/// Whether the settings ask for Frame Warp (off by default).
static WANTED: AtomicBool = AtomicBool::new(false);

/// Frame generation by a generator other than XeFG running now. XeFG is handled with its inputs warped.
fn other_frame_generation_running() -> bool {
    crate::dlssfg::generated_each() != 0
        || (crate::slfg::live() && crate::dlssfg::asked_count() != 0)
}

/// Whether Frame Warp may act at the present: asked for and no generator other than XeFG is running.
pub(crate) fn wanted() -> bool {
    WANTED.load(Relaxed) && !other_frame_generation_running()
}

/// Whether the option is on, whether or not it can act this frame.
pub(crate) fn asked() -> bool {
    WANTED.load(Relaxed)
}

/// Asks for Frame Warp (`on`) or off, from the settings or the menu.
pub fn set(on: bool) {
    WANTED.store(on, Relaxed);
}

/// For the settings menu: empty while it can act, otherwise why not.
pub fn status() -> String {
    if !asked() {
        return String::new();
    }
    if other_frame_generation_running() {
        return joshua_core::i18n::text("status.framewarp_frame_generation").to_owned();
    }
    String::new()
}

/// Once: the present had the interface in the scene (one plane), so warping would have moved the HUD.
pub(crate) fn ui_missing() {
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        tracing::info!("Frame Warp: the present has a single plane (the interface is in the scene); not warping");
    }
}

/// How many frames have been warped, and a line at the first and every 300 after.
fn note_applied(inputs: &WarpInputs) {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    static FIRST: AtomicBool = AtomicBool::new(false);
    let r = inputs.rotation;
    let trace = r[0][0] + r[1][1] + r[2][2];
    let degrees = ((trace - 1.0) * 0.5).clamp(-1.0, 1.0).acos().to_degrees();
    let n = COUNT.fetch_add(1, Relaxed) + 1;
    if !FIRST.swap(true, Relaxed) {
        tracing::info!(degrees, "Frame Warp: first late turn applied");
    } else if n % 300 == 0 {
        tracing::info!(frames = n, degrees, "Frame Warp: turning frames warped so far, this one's turn");
    }
}

// ---------------------------------------------------------------------------------------------------------
// Camera-turn prediction.
// ---------------------------------------------------------------------------------------------------------

/// Largest turn predicted ahead, in radians (~2.2 degrees).
const MAX_WARP: f32 = 0.0384;
/// Part of the last frame's turn carried into the prediction.
const DAMPING: f32 = 0.8;
/// Below this turn (radians, ~0.015 degrees) the camera counts as still.
const STILL: f32 = 0.00026;
/// A turn larger than this in one frame is a cut or a teleport, not a camera move (~15 degrees).
const CUT: f32 = 0.26;

/// Row-vector 3x3 identity.
pub(crate) const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Rotation part (camera to world, row-vector) of a camera's `to_world` matrix.
pub(crate) fn rotation_of(to_world: [[f32; 4]; 4]) -> [[f32; 3]; 3] {
    [
        [to_world[0][0], to_world[0][1], to_world[0][2]],
        [to_world[1][0], to_world[1][1], to_world[1][2]],
        [to_world[2][0], to_world[2][1], to_world[2][2]],
    ]
}

/// Row-vector product `a * b` of two 3x3 matrices.
fn mul(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out = [[0.0f32; 3]; 3];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    out
}

/// Transpose of a 3x3 matrix.
fn transpose(a: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out = [[0.0f32; 3]; 3];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = a[j][i];
        }
    }
    out
}

/// Rotation matrix (row-vector convention) of the rotation vector `w` (axis * angle, radians).
fn rotation_from_vector(w: [f32; 3]) -> [[f32; 3]; 3] {
    let angle = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
    if angle < 1e-8 {
        return IDENTITY;
    }
    let (x, y, z) = (w[0] / angle, w[1] / angle, w[2] / angle);
    // Row-vector skew matrix: v' = v + v x w uses the transpose of the column-vector cross matrix.
    let k = [[0.0, z, -y], [-z, 0.0, x], [y, -x, 0.0]];
    let k2 = mul(k, k);
    let (s, c) = (angle.sin(), 1.0 - angle.cos());
    let mut out = [[0.0f32; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = (if i == j { 1.0 } else { 0.0 }) + s * k[i][j] + c * k2[i][j];
        }
    }
    out
}

/// Rotation vector (axis * angle, radians; row-vector convention) of a rotation matrix.
fn vector_from_rotation(r: [[f32; 3]; 3]) -> [f32; 3] {
    let trace = r[0][0] + r[1][1] + r[2][2];
    let cos = ((trace - 1.0) * 0.5).clamp(-1.0, 1.0);
    let angle = cos.acos();
    if angle < 1e-6 {
        return [0.0; 3];
    }
    if angle > std::f32::consts::PI - 1e-3 {
        // Near half a turn the skew part vanishes; no useful small-turn prediction from it.
        return [0.0; 3];
    }
    let factor = angle / (2.0 * angle.sin());
    [
        factor * (r[1][2] - r[2][1]),
        factor * (r[2][0] - r[0][2]),
        factor * (r[0][1] - r[1][0]),
    ]
}

/// What the picture warp needs: the rotation `A` that takes a ray of the predicted camera to the rendered one
/// (`r_s = r_t * A`, both in camera space) and the projection scale.
#[derive(Clone, Copy)]
pub(crate) struct WarpInputs {
    pub(crate) rotation: [[f32; 3]; 3],
    /// 1/(tan(fov/2)*aspect) and 1/tan(fov/2).
    pub(crate) sx: f32,
    pub(crate) sy: f32,
}

/// The predicted turn: the local camera rotation `D` (to turn the camera record for XeFG) and the picture warp.
pub(crate) struct Prediction {
    pub(crate) local: [[f32; 3]; 3],
    pub(crate) color: WarpInputs,
}

/// Predicts the turn from the current camera to the next one: the previous frame's turn (in camera-local
/// yaw/pitch) damped and clamped, applied after the current camera. `prev` and `cur` are camera-to-world
/// rotations. `fov` is the vertical field of view in radians and `aspect` width/height.
/// `None` when the camera is still, the history is missing, or the last step was a cut.
pub(crate) fn predict(
    prev: Option<[[f32; 3]; 3]>,
    cur: [[f32; 3]; 3],
    fov: f32,
    aspect: f32,
) -> Option<Prediction> {
    let prev = prev?;
    // The last frame's turn, in camera-local axes: R_cur = R_prev * delta.
    let delta = mul(transpose(prev), cur);
    let mut turn = vector_from_rotation(delta);
    let total = (turn[0] * turn[0] + turn[1] * turn[1] + turn[2] * turn[2]).sqrt();
    if !total.is_finite() || total < STILL {
        return None;
    }
    if total > CUT {
        return None;
    }
    // Camera-local yaw (around up, Y) and pitch (around right, X); roll is not predicted.
    turn[2] = 0.0;
    let mut predicted = [turn[0] * DAMPING, turn[1] * DAMPING, 0.0];
    let length = (predicted[0] * predicted[0] + predicted[1] * predicted[1]).sqrt();
    if length < STILL {
        return None;
    }
    if length > MAX_WARP {
        let scale = MAX_WARP / length;
        predicted[0] *= scale;
        predicted[1] *= scale;
    }
    if !(fov > 0.01 && fov < 3.1 && aspect > 0.1 && aspect < 10.0) {
        return None;
    }
    let tan_half = (fov * 0.5).tan();
    // The predicted camera: R_t = R_cur * D. A ray of the predicted camera seen by the rendered camera is
    // r_s = r_t * R_t * R_cur^T = r_t * A, so A = R_cur * D * R_cur^T (the turn carried into world axes).
    let local = rotation_from_vector(predicted);
    let rotation = mul(mul(cur, local), transpose(cur));
    Some(Prediction {
        local,
        color: WarpInputs { rotation, sx: 1.0 / (tan_half * aspect), sy: 1.0 / tan_half },
    })
}

/// What XeFG needs when the real frame is warped: the picture warp and the previous frame's warp rotation
/// for the motion vectors; the projection matrices for the depth; and the predicted camera to give XeFG.
pub(crate) struct XefgWarpPlan {
    pub(crate) color: WarpInputs,
    /// `A` of the frame before, identity if that frame was not warped.
    pub(crate) prev_rotation: [[f32; 3]; 3],
    /// The projection's depth terms (`a`, `b`): clip.z = a*cam.z + b, clip.w = -cam.z.
    pub(crate) proj_a: f32,
    pub(crate) proj_b: f32,
    /// The predicted camera for XeFG: world-to-view and view-to-clip (row-vector, row-major).
    pub(crate) target_camera: ([[f32; 4]; 4], [[f32; 4]; 4]),
}

// ---------------------------------------------------------------------------------------------------------
// GPU passes.
// ---------------------------------------------------------------------------------------------------------

fn root_param_constants(register: u32, count: u32) -> D3D12_ROOT_PARAMETER {
    D3D12_ROOT_PARAMETER {
        ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
        Anonymous: D3D12_ROOT_PARAMETER_0 {
            Constants: D3D12_ROOT_CONSTANTS {
                ShaderRegister: register,
                RegisterSpace: 0,
                Num32BitValues: count,
            },
        },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    }
}

/// The root signature, pipelines, and descriptor heap, made once for the run.
struct Shared {
    root: ID3D12RootSignature,
    color_vs: Vec<u8>,
    color_ps: Vec<u8>,
    color_psos: Mutex<Vec<(i32, ID3D12PipelineState)>>,
    depth_pso: ID3D12PipelineState,
    mv2_pso: ID3D12PipelineState,
    mv4_pso: ID3D12PipelineState,
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Shared {}
// SAFETY: as above.
unsafe impl Sync for Shared {}

fn shared(device: &ID3D12Device) -> Result<&'static Shared, String> {
    static SHARED: OnceLock<Result<Shared, String>> = OnceLock::new();
    SHARED.get_or_init(|| Shared::new(device)).as_ref().map_err(Clone::clone)
}

fn compute_pso(device: &ID3D12Device, root: &ID3D12RootSignature, code: &[u8]) -> Result<ID3D12PipelineState, String> {
    // SAFETY: valid root signature and code live through the call.
    unsafe {
        device
            .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            })
            .map_err(|e| format!("pipeline ({e})"))
    }
}

impl Shared {
    fn new(device: &ID3D12Device) -> Result<Shared, String> {
        let ranges = [
            D3D12_DESCRIPTOR_RANGE {
                RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
                NumDescriptors: 1,
                BaseShaderRegister: 0,
                RegisterSpace: 0,
                OffsetInDescriptorsFromTableStart: 0,
            },
            D3D12_DESCRIPTOR_RANGE {
                RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
                NumDescriptors: 1,
                BaseShaderRegister: 0,
                RegisterSpace: 0,
                OffsetInDescriptorsFromTableStart: 1,
            },
        ];
        let params = [
            root_param_constants(0, PARAMS),
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                        NumDescriptorRanges: ranges.len() as u32,
                        pDescriptorRanges: ranges.as_ptr(),
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
            root_param_constants(1, EXTRA),
        ];
        let sampler = |filter: D3D12_FILTER, register: u32| D3D12_STATIC_SAMPLER_DESC {
            Filter: filter,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
            MaxLOD: f32::MAX,
            ShaderRegister: register,
            RegisterSpace: 0,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            ..Default::default()
        };
        let samplers = [
            sampler(D3D12_FILTER_MIN_MAG_MIP_LINEAR, 0),
            sampler(D3D12_FILTER_MIN_MAG_MIP_POINT, 1),
        ];
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            NumStaticSamplers: samplers.len() as u32,
            pStaticSamplers: samplers.as_ptr(),
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        // SAFETY: the description points at live parameters and samplers; blob bytes are used before drop;
        // plain heap creation and queries.
        unsafe {
            let mut blob: Option<windows::Win32::Graphics::Direct3D::ID3DBlob> = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)
                .map_err(|e| format!("root signature ({e})"))?;
            let blob = blob.ok_or("root signature (no blob)")?;
            let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
            let root: ID3D12RootSignature =
                device.CreateRootSignature(0, bytes).map_err(|e| format!("root signature ({e})"))?;
            let views: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: kind,
                    NumDescriptors: TABLE * TABLES,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
                .map_err(|e| format!("heap ({e})"))?;
            let color_src = format!("#define MODE_COLOR\n{SOURCE}");
            let color_vs = crate::host::compile(&color_src, windows::core::s!("vs_main"), windows::core::s!("vs_5_1"))
                .map_err(|e| format!("color vertex shader ({e})"))?;
            let color_ps = crate::host::compile(&color_src, windows::core::s!("ps_color"), windows::core::s!("ps_5_1"))
                .map_err(|e| format!("color pixel shader ({e})"))?;
            let depth_src = format!("#define MODE_DEPTH\n{SOURCE}");
            let depth_code =
                crate::host::compile(&depth_src, windows::core::s!("cs_depth"), windows::core::s!("cs_5_1"))
                    .map_err(|e| format!("depth shader ({e})"))?;
            let mv2_src = format!("#define MODE_MV\n{SOURCE}");
            let mv2_code = crate::host::compile(&mv2_src, windows::core::s!("cs_mv"), windows::core::s!("cs_5_1"))
                .map_err(|e| format!("motion vector shader ({e})"))?;
            let mv4_src = format!("#define MODE_MV\n#define MV_VEC4 1\n{SOURCE}");
            let mv4_code = crate::host::compile(&mv4_src, windows::core::s!("cs_mv"), windows::core::s!("cs_5_1"))
                .map_err(|e| format!("motion vector shader ({e})"))?;
            let depth_pso = compute_pso(device, &root, &depth_code)?;
            let mv2_pso = compute_pso(device, &root, &mv2_code)?;
            let mv4_pso = compute_pso(device, &root, &mv4_code)?;
            Ok(Shared {
                cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                step: device.GetDescriptorHandleIncrementSize(kind),
                views,
                root,
                color_vs,
                color_ps,
                color_psos: Mutex::new(Vec::new()),
                depth_pso,
                mv2_pso,
                mv4_pso,
                next: AtomicU32::new(0),
            })
        }
    }

    /// The color pipeline for a render target of `format`, made once per format.
    fn color_pso(&self, device: &ID3D12Device, format: DXGI_FORMAT) -> Option<ID3D12PipelineState> {
        let mut made = self.color_psos.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, pso)) = made.iter().find(|(f, _)| *f == format.0) {
            return Some(pso.clone());
        }
        // SAFETY: live blobs, root signature and descriptions through the call.
        let pso: ID3D12PipelineState = unsafe {
            let mut desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&self.root),
                VS: D3D12_SHADER_BYTECODE {
                    pShaderBytecode: self.color_vs.as_ptr().cast(),
                    BytecodeLength: self.color_vs.len(),
                },
                PS: D3D12_SHADER_BYTECODE {
                    pShaderBytecode: self.color_ps.as_ptr().cast(),
                    BytecodeLength: self.color_ps.len(),
                },
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC {
                    FillMode: D3D12_FILL_MODE_SOLID,
                    CullMode: D3D12_CULL_MODE_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                NumRenderTargets: 1,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                ..Default::default()
            };
            desc.RTVFormats[0] = format;
            desc.BlendState.RenderTarget[0].RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8;
            match device.CreateGraphicsPipelineState(&desc) {
                Ok(pso) => pso,
                Err(e) => {
                    static SAID: AtomicBool = AtomicBool::new(false);
                    if !SAID.swap(true, Relaxed) {
                        tracing::warn!(error = %e, format = format.0, "Frame Warp: no color pipeline for this format");
                    }
                    return None;
                }
            }
        };
        made.push((format.0, pso.clone()));
        Some(pso)
    }
}

fn make_texture(desc: &D3D12_RESOURCE_DESC, state: D3D12_RESOURCE_STATES, what: &str) -> Option<ID3D12Resource> {
    let host = crate::host::host()?;
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation of a texture of ours.
    match unsafe { host.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, state, None, &mut made) } {
        Ok(()) => made.inspect(|t| {
            crate::hostmem::committed(crate::hostmem::Pool::FrameGen, &heap, t);
            crate::residency::set_resource(&host.device, t, crate::residency::Priority::Critical);
        }),
        Err(e) => {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Relaxed) {
                tracing::warn!(error = %e, what, "Frame Warp: a texture of ours could not be made (said once)");
            }
            None
        }
    }
}

fn texture_desc(size: [u32; 2], format: DXGI_FORMAT, flags: D3D12_RESOURCE_FLAGS) -> D3D12_RESOURCE_DESC {
    D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Alignment: 0,
        Width: u64::from(size[0].max(1)),
        Height: size[1].max(1),
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags: flags,
    }
}

/// A texture format a typed shader view can read the scene's bytes through.
fn srv_format(format: DXGI_FORMAT) -> DXGI_FORMAT {
    match format {
        DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_B8G8R8A8_UNORM_SRGB => DXGI_FORMAT_B8G8R8A8_UNORM,
        other => other,
    }
}

/// A format a typed shader can read a depth texture through.
fn depth_srv_format(format: DXGI_FORMAT) -> DXGI_FORMAT {
    match format {
        DXGI_FORMAT_D32_FLOAT | DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_R32_FLOAT => DXGI_FORMAT_R32_FLOAT,
        DXGI_FORMAT_D32_FLOAT_S8X24_UINT | DXGI_FORMAT_R32G8X24_TYPELESS => {
            DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS
        }
        DXGI_FORMAT_D24_UNORM_S8_UINT | DXGI_FORMAT_R24G8_TYPELESS => DXGI_FORMAT_R24_UNORM_X8_TYPELESS,
        DXGI_FORMAT_D16_UNORM | DXGI_FORMAT_R16_TYPELESS => DXGI_FORMAT_R16_UNORM,
        other => other,
    }
}

/// A motion vector format our shader can write (typed UAV) and read: the shader's channels and its view
/// formats. `None` for a format typed UAVs do not carry.
fn mv_views(format: DXGI_FORMAT) -> Option<(bool, DXGI_FORMAT, DXGI_FORMAT)> {
    Some(match format {
        DXGI_FORMAT_R16G16_FLOAT => (false, DXGI_FORMAT_R16G16_FLOAT, DXGI_FORMAT_R16G16_FLOAT),
        DXGI_FORMAT_R32G32_FLOAT => (false, DXGI_FORMAT_R32G32_FLOAT, DXGI_FORMAT_R32G32_FLOAT),
        DXGI_FORMAT_R16G16_TYPELESS => (false, DXGI_FORMAT_R16G16_FLOAT, DXGI_FORMAT_R16G16_FLOAT),
        DXGI_FORMAT_R32G32_TYPELESS => (false, DXGI_FORMAT_R32G32_FLOAT, DXGI_FORMAT_R32G32_FLOAT),
        DXGI_FORMAT_R16G16B16A16_FLOAT => (true, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R16G16B16A16_FLOAT),
        DXGI_FORMAT_R32G32B32A32_FLOAT => (true, DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT),
        DXGI_FORMAT_R16G16B16A16_TYPELESS => {
            (true, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R16G16B16A16_FLOAT)
        }
        _ => return None,
    })
}

/// The warp's color picture: the present's size and format, written by the color pass, read by XeFG or copied
/// to the back buffer. Left in a copy-source state after each use.
struct ColorTarget {
    size: [u32; 2],
    format: DXGI_FORMAT,
    resource: ID3D12Resource,
}
static COLOR: Mutex<Option<ColorTarget>> = Mutex::new(None);

fn color_target(size: [u32; 2], format: DXGI_FORMAT) -> Option<ID3D12Resource> {
    let mut slot = COLOR.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = slot.as_ref()
        && t.size == size
        && t.format == format
    {
        return Some(t.resource.clone());
    }
    let desc = texture_desc(size, format, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
    let made = make_texture(&desc, D3D12_RESOURCE_STATE_COPY_SOURCE, "its color picture")?;
    tracing::info!(width = size[0], height = size[1], format = format.0, "Frame Warp: its picture texture is made");
    *slot = Some(ColorTarget { size, format, resource: made.clone() });
    Some(made)
}

/// The warp's depth copy for XeFG: R32_FLOAT at the render size, written by the depth pass.
struct SizeTarget {
    size: [u32; 2],
    resource: ID3D12Resource,
}
static DEPTH: Mutex<Option<SizeTarget>> = Mutex::new(None);

fn depth_target(size: [u32; 2]) -> Option<ID3D12Resource> {
    let mut slot = DEPTH.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = slot.as_ref()
        && t.size == size
    {
        return Some(t.resource.clone());
    }
    let desc = texture_desc(size, DXGI_FORMAT_R32_FLOAT, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
    let made = make_texture(&desc, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, "its warped depth")?;
    *slot = Some(SizeTarget { size, resource: made.clone() });
    Some(made)
}

/// The warp's motion vectors for XeFG: the original vector format at the render size.
struct MvTarget {
    size: [u32; 2],
    format: DXGI_FORMAT,
    resource: ID3D12Resource,
}
static VECTORS: Mutex<Option<MvTarget>> = Mutex::new(None);

fn mv_target(size: [u32; 2], format: DXGI_FORMAT) -> Option<ID3D12Resource> {
    let mut slot = VECTORS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = slot.as_ref()
        && t.size == size
        && t.format == format
    {
        return Some(t.resource.clone());
    }
    let desc = texture_desc(size, format, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
    let made = make_texture(&desc, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, "its warped motion vectors")?;
    *slot = Some(MvTarget { size, format, resource: made.clone() });
    Some(made)
}

fn put_mat3(dst: &mut [u32], at: usize, m: &[[f32; 3]; 3]) {
    for i in 0..3 {
        for j in 0..3 {
            dst[at + i * 4 + j] = m[i][j].to_bits();
        }
        dst[at + i * 4 + 3] = 0;
    }
}

fn slot_of(shared: &Shared) -> u32 {
    (shared.next.fetch_add(1, Relaxed) % TABLES) * TABLE
}

/// Draws `scene` (in a shader-read layout) rotated to the predicted camera into our color target (same format
/// as the present), returned in a copy-source state.
fn warp_color(
    shared: &Shared,
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    scene: &ID3D12Resource,
    size: [u32; 2],
    format: DXGI_FORMAT,
    inputs: &WarpInputs,
) -> Option<ID3D12Resource> {
    let target = color_target(size, format)?;
    let pso = shared.color_pso(&host.device, format)?;
    // SAFETY: a live scene texture.
    let scene_format = srv_format(unsafe { scene.GetDesc() }.Format);
    let srv = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: scene_format,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() },
        },
    };
    let slot = slot_of(shared);
    let cpu0 = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: shared.cpu + (slot * shared.step) as usize };
    let table = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: shared.gpu + u64::from(slot * shared.step) };
    // SAFETY: live resource and a slot of our heap.
    unsafe {
        host.device.CreateShaderResourceView(scene, Some(&srv), cpu0);
        crate::shows::wrote(cpu0, Some(scene), "as Frame Warp's scene");
    }
    let mut params = [0u32; PARAMS as usize];
    put_mat3(&mut params, 0, &inputs.rotation);
    params[12] = inputs.sx.to_bits();
    params[13] = inputs.sy.to_bits();
    params[16] = size[0];
    params[17] = size[1];
    // SAFETY: open list; live objects; target's view through the host's RTV ring; all resources stay alive
    // until the list has run.
    unsafe {
        list.ResourceBarrier(&[transition(
            &target,
            D3D12_RESOURCE_STATE_COPY_SOURCE,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
        )]);
        list.SetDescriptorHeaps(&[Some(shared.views.clone())]);
        list.SetGraphicsRootSignature(&shared.root);
        list.SetPipelineState(&pso);
        list.SetGraphicsRoot32BitConstants(0, PARAMS, params.as_ptr().cast(), 0);
        list.SetGraphicsRootDescriptorTable(1, table);
        let rtv = host.rtv(0, Some(&target), None);
        list.OMSetRenderTargets(1, Some(&rtv), false, None);
        list.RSSetViewports(&[D3D12_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: size[0] as f32,
            Height: size[1] as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        }]);
        list.RSSetScissorRects(&[windows::Win32::Foundation::RECT {
            left: 0,
            top: 0,
            right: size[0] as i32,
            bottom: size[1] as i32,
        }]);
        list.IASetPrimitiveTopology(windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY(4));
        list.DrawInstanced(3, 1, 0, 0);
        list.ResourceBarrier(&[transition(
            &target,
            D3D12_RESOURCE_STATE_RENDER_TARGET,
            D3D12_RESOURCE_STATE_COPY_SOURCE,
        )]);
    }
    Some(target)
}

/// Moves `depth` (in a shader-read layout) to the predicted camera into our R32_FLOAT depth target.
fn warp_depth(
    shared: &Shared,
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    depth: &ID3D12Resource,
    plan: &XefgWarpPlan,
) -> Option<ID3D12Resource> {
    // SAFETY: a live depth texture.
    let desc = unsafe { depth.GetDesc() };
    let size = [desc.Width as u32, desc.Height];
    let target = depth_target(size)?;
    let srv = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: depth_srv_format(desc.Format),
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() },
        },
    };
    let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: DXGI_FORMAT_R32_FLOAT,
        ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 },
        },
    };
    let slot = slot_of(shared);
    let cpu = |at: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: shared.cpu + ((slot + at) * shared.step) as usize };
    let table = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: shared.gpu + u64::from(slot * shared.step) };
    // SAFETY: live resources and slots of our heap.
    unsafe {
        host.device.CreateShaderResourceView(depth, Some(&srv), cpu(0));
        host.device.CreateUnorderedAccessView(&target, None::<&ID3D12Resource>, Some(&uav), cpu(1));
        crate::shows::wrote(cpu(0), Some(depth), "as Frame Warp's depth");
        crate::shows::wrote(cpu(1), Some(&target), "as Frame Warp's warped depth");
    }
    let mut params = [0u32; PARAMS as usize];
    put_mat3(&mut params, 0, &plan.color.rotation);
    params[12] = plan.color.sx.to_bits();
    params[13] = plan.color.sy.to_bits();
    params[14] = plan.proj_a.to_bits();
    params[15] = plan.proj_b.to_bits();
    params[16] = size[0];
    params[17] = size[1];
    // SAFETY: open list; live objects; resources live until the list has run.
    unsafe {
        list.ResourceBarrier(&[transition(
            &target,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
        )]);
        list.SetDescriptorHeaps(&[Some(shared.views.clone())]);
        list.SetComputeRootSignature(&shared.root);
        list.SetPipelineState(&shared.depth_pso);
        list.SetComputeRoot32BitConstants(0, PARAMS, params.as_ptr().cast(), 0);
        list.SetComputeRootDescriptorTable(1, table);
        list.Dispatch(size[0].div_ceil(8), size[1].div_ceil(8), 1);
        list.ResourceBarrier(&[transition(
            &target,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
        )]);
    }
    Some(target)
}

/// Recomputes `vectors` (in a shader-read layout) for the warped frame into our vector target of the same
/// format, using this frame's warp and `plan.prev_rotation` for the frame before.
fn warp_vectors(
    shared: &Shared,
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    vectors: &ID3D12Resource,
    plan: &XefgWarpPlan,
    vectors_scale: [f32; 2],
) -> Option<ID3D12Resource> {
    // SAFETY: a live texture.
    let desc = unsafe { vectors.GetDesc() };
    let size = [desc.Width as u32, desc.Height];
    let Some((vec4, srv_format, uav_format)) = mv_views(desc.Format) else {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::warn!(format = desc.Format.0, "Frame Warp: motion vectors of this format cannot be warped; XeFG gets the frame unwarped");
        }
        return None;
    };
    let target = mv_target(size, uav_format)?;
    let srv = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: srv_format,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() },
        },
    };
    let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: uav_format,
        ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 },
        },
    };
    let slot = slot_of(shared);
    let cpu = |at: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: shared.cpu + ((slot + at) * shared.step) as usize };
    let table = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: shared.gpu + u64::from(slot * shared.step) };
    // SAFETY: live resources and slots of our heap.
    unsafe {
        host.device.CreateShaderResourceView(vectors, Some(&srv), cpu(0));
        host.device.CreateUnorderedAccessView(&target, None::<&ID3D12Resource>, Some(&uav), cpu(1));
        crate::shows::wrote(cpu(0), Some(vectors), "as Frame Warp's motion vectors");
        crate::shows::wrote(cpu(1), Some(&target), "as Frame Warp's warped motion vectors");
    }
    let mut params = [0u32; PARAMS as usize];
    put_mat3(&mut params, 0, &plan.color.rotation);
    params[12] = plan.color.sx.to_bits();
    params[13] = plan.color.sy.to_bits();
    params[16] = size[0];
    params[17] = size[1];
    let mut extra = [0u32; EXTRA as usize];
    put_mat3(&mut extra, 0, &plan.prev_rotation);
    extra[12] = vectors_scale[0].to_bits();
    extra[13] = vectors_scale[1].to_bits();
    let pso = if vec4 { &shared.mv4_pso } else { &shared.mv2_pso };
    // SAFETY: open list; live objects; resources live until the list has run.
    unsafe {
        list.ResourceBarrier(&[transition(
            &target,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
        )]);
        list.SetDescriptorHeaps(&[Some(shared.views.clone())]);
        list.SetComputeRootSignature(&shared.root);
        list.SetPipelineState(pso);
        list.SetComputeRoot32BitConstants(0, PARAMS, params.as_ptr().cast(), 0);
        list.SetComputeRoot32BitConstants(2, EXTRA, extra.as_ptr().cast(), 0);
        list.SetComputeRootDescriptorTable(1, table);
        list.Dispatch(size[0].div_ceil(8), size[1].div_ceil(8), 1);
        list.ResourceBarrier(&[transition(
            &target,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
        )]);
    }
    Some(target)
}

/// Warps the scene and the depth/motion vector copies XeFG takes, for the present that is passing `inputs` to
/// XeFG: draws the scene rotated into our color target (returned, in a copy-source state, for XeFG's HUD-less
/// picture and the back buffer) and replaces `inputs`' depth, motion vectors and camera with the warped ones
/// and the predicted camera. Returns `None` if any pass cannot be made; `inputs` is then left as it was.
pub(crate) fn warp_for_xefg(
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    scene: &ID3D12Resource,
    size: [u32; 2],
    format: DXGI_FORMAT,
    inputs: &mut crate::dlssfg::XefgInputs,
    plan: &XefgWarpPlan,
) -> Option<ID3D12Resource> {
    let shared = match shared(&host.device) {
        Ok(shared) => shared,
        Err(why) => {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Relaxed) {
                tracing::warn!(error = %why, "Frame Warp: no pass; XeFG gets the frame as it is");
            }
            return None;
        }
    };
    let color = warp_color(shared, host, list, scene, size, format, &plan.color)?;
    let depth = warp_depth(shared, host, list, &inputs.depth, plan)?;
    let vectors = warp_vectors(shared, host, list, &inputs.vectors, plan, inputs.vectors_scale)?;
    inputs.depth = depth;
    inputs.vectors = vectors;
    inputs.camera = Some(plan.target_camera);
    note_applied(&plan.color);
    Some(color)
}

/// Without XeFG: warps `scene` and copies it over `back` (which the caller has in a copy-destination state).
pub(crate) fn warp_and_copy(
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    scene: &ID3D12Resource,
    size: [u32; 2],
    format: DXGI_FORMAT,
    inputs: &WarpInputs,
) -> bool {
    let shared = match shared(&host.device) {
        Ok(shared) => shared,
        Err(why) => {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Relaxed) {
                tracing::warn!(error = %why, "Frame Warp: no pass; the picture is shown as it is");
            }
            return false;
        }
    };
    let Some(color) = warp_color(shared, host, list, scene, size, format, inputs) else { return false };
    // SAFETY: both are live textures of the same size and format; the color target is in a copy-source state.
    unsafe { list.CopyResource(back, &color) };
    note_applied(inputs);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    fn row_mul(v: [f32; 3], m: [[f32; 3]; 3]) -> [f32; 3] {
        [
            v[0] * m[0][0] + v[1] * m[1][0] + v[2] * m[2][0],
            v[0] * m[0][1] + v[1] * m[1][1] + v[2] * m[2][1],
            v[0] * m[0][2] + v[1] * m[1][2] + v[2] * m[2][2],
        ]
    }

    #[test]
    fn still_camera_does_not_warp() {
        assert!(predict(Some(IDENTITY), IDENTITY, 1.0, 16.0 / 9.0).is_none());
        assert!(predict(None, IDENTITY, 1.0, 16.0 / 9.0).is_none());
    }

    #[test]
    fn a_constant_yaw_turn_is_extrapolated_damped_and_clamped() {
        // Row-vector rotation about up (+Y) by 1 degree per frame.
        let step = 1.0f32.to_radians();
        let r = rotation_from_vector([0.0, step, 0.0]);
        let turn = predict(Some(IDENTITY), r, 1.0, 16.0 / 9.0).expect("a turn is predicted");
        let got = vector_from_rotation(turn.color.rotation);
        assert!(close(got[1], step * DAMPING), "yaw {} vs {}", got[1], step * DAMPING);
        assert!(got[0].abs() < 1e-5 && got[2].abs() < 1e-5);
        // A pure turn about the camera's up is the same in world and camera axes.
        for i in 0..3 {
            for j in 0..3 {
                assert!(close(turn.local[i][j], turn.color.rotation[i][j]));
            }
        }
        // A very fast turn is clamped to MAX_WARP.
        let fast = rotation_from_vector([0.0, 0.2, 0.0]);
        let turn = predict(Some(IDENTITY), fast, 1.0, 16.0 / 9.0).expect("clamped");
        let got = vector_from_rotation(turn.color.rotation);
        assert!(close((got[0] * got[0] + got[1] * got[1]).sqrt(), MAX_WARP));
    }

    #[test]
    fn the_warp_rotation_takes_a_predicted_camera_ray_to_the_rendered_camera() {
        // A camera facing left and pitched, turning a small yaw and pitch step.
        let yaw = |deg: f32| rotation_from_vector([0.0, deg.to_radians(), 0.0]);
        let pitch = |deg: f32| rotation_from_vector([deg.to_radians(), 0.0, 0.0]);
        let prev = mul(yaw(30.0), pitch(10.0));
        let cur = mul(yaw(35.0), pitch(13.0));
        let turn = predict(Some(prev), cur, 1.0, 16.0 / 9.0).expect("turning");
        // A ray of the predicted camera (target = cur * local) seen by the rendered camera:
        // r_s = r_t * cur * local * cur^T.
        let target = mul(cur, turn.local);
        for rt in [[0.2, -0.1, -1.0], [-0.4, 0.3, -1.0], [0.0, 0.0, -1.0]] {
            let via_world_source = row_mul(row_mul(rt, target), transpose(cur));
            let via_warp = row_mul(rt, turn.color.rotation);
            for k in 0..3 {
                assert!(close(via_world_source[k], via_warp[k]), "{via_world_source:?} vs {via_warp:?}");
            }
        }
    }

    #[test]
    fn a_cut_is_not_predicted() {
        let cut = rotation_from_vector([0.0, 0.6, 0.0]);
        assert!(predict(Some(IDENTITY), cut, 1.0, 16.0 / 9.0).is_none());
    }

    #[test]
    fn the_warp_shaders_compile() {
        let mk = |prefix: &str, entry: &str, target: &str| {
            let source = format!("{prefix}\n{SOURCE}");
            let entry = std::ffi::CString::new(entry).unwrap();
            let target = std::ffi::CString::new(target).unwrap();
            crate::host::compile(
                &source,
                windows::core::PCSTR(entry.as_ptr().cast()),
                windows::core::PCSTR(target.as_ptr().cast()),
            )
        };
        mk("#define MODE_COLOR", "vs_main", "vs_5_1").expect("color vs");
        mk("#define MODE_COLOR", "ps_color", "ps_5_1").expect("color ps");
        mk("#define MODE_DEPTH", "cs_depth", "cs_5_1").expect("depth cs");
        mk("#define MODE_MV", "cs_mv", "cs_5_1").expect("mv cs vec2");
        mk("#define MODE_MV\n#define MV_VEC4 1", "cs_mv", "cs_5_1").expect("mv cs vec4");
    }
}
