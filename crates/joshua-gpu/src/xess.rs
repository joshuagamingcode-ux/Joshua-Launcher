//! Intel XeSS Super Resolution (`libxess.dll`), in place of the title's
//! FidelityFX upscaler: the fourth answer of [`crate::dlss`], next to DLSS,
//! FSR and DittoSR.
//!
//! Nothing of Intel's is part of this program: the library is loaded by
//! function pointer from the folder `LARP_XESS_PATH` names, else `xess\`
//! beside `larp.exe`, else `%LOCALAPPDATA%\JoshuaLauncher\xess` (where the
//! launcher downloads the official Intel XeSS SDK). The API is the public one
//! of the SDK's headers (`xess.h`, `xess_d3d12.h`).
//!
//! A context is made when the title makes its FidelityFX context and is
//! initialised at the first dispatch, once the render and output sizes are
//! known. Inputs are read as the title states them, moved to the state XeSS
//! asks for (`NON_PIXEL_SHADER_RESOURCE`, output `UNORDERED_ACCESS`) where
//! needed and put back afterwards.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

use windows::core::Interface;

use crate::ffx;
use crate::object::This;

const OK: i32 = 0;

const XESS_INIT_FLAG_HIGH_RES_MV: u32 = 1 << 0;
const XESS_INIT_FLAG_INVERTED_DEPTH: u32 = 1 << 1;
const XESS_INIT_FLAG_EXPOSURE_SCALE_TEXTURE: u32 = 1 << 2;
const XESS_INIT_FLAG_JITTERED_MV: u32 = 1 << 7;
const XESS_INIT_FLAG_LDR_INPUT_COLOR: u32 = 1 << 6;
const XESS_INIT_FLAG_ENABLE_AUTOEXPOSURE: u32 = 1 << 8;

const QUALITY_ULTRA_PERFORMANCE: i32 = 100;
const QUALITY_PERFORMANCE: i32 = 101;
const QUALITY_BALANCED: i32 = 102;
const QUALITY_QUALITY: i32 = 103;
const QUALITY_AA: i32 = 106;

// The title's FidelityFX create/dispatch flags (`ffx_upscale.h`).
const FFX_HDR: u32 = 1 << 0;
const FFX_DISPLAY_RESOLUTION_MV: u32 = 1 << 1;
const FFX_MV_JITTERED: u32 = 1 << 2;
const FFX_DEPTH_INVERTED: u32 = 1 << 3;
const FFX_AUTO_EXPOSURE: u32 = 1 << 5;

/// `xess_2d_t`: a width and a height (or an x/y coordinate).
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Dims {
    x: u32,
    y: u32,
}

/// `xess_version_t`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Version {
    major: u16,
    minor: u16,
    patch: u16,
    reserved: u16,
}

/// `xess_d3d12_init_params_t`.
#[repr(C)]
struct InitParams {
    output_resolution: Dims,
    quality_setting: i32,
    init_flags: u32,
    creation_node_mask: u32,
    visible_node_mask: u32,
    temp_buffer_heap: *mut c_void,
    buffer_heap_offset: u64,
    temp_texture_heap: *mut c_void,
    texture_heap_offset: u64,
    pipeline_library: *mut c_void,
}

/// `xess_d3d12_execute_params_t`.
#[repr(C)]
struct ExecuteParams {
    color: *mut c_void,
    velocity: *mut c_void,
    depth: *mut c_void,
    exposure_texture: *mut c_void,
    responsive_pixel_mask: *mut c_void,
    output: *mut c_void,
    jitter_x: f32,
    jitter_y: f32,
    exposure_scale: f32,
    reset_history: u32,
    input_width: u32,
    input_height: u32,
    input_color_base: Dims,
    input_motion_vector_base: Dims,
    input_depth_base: Dims,
    input_responsive_mask_base: Dims,
    reserved0: Dims,
    output_color_base: Dims,
    descriptor_heap: *mut c_void,
    descriptor_heap_offset: u32,
}

const _: () = {
    assert!(std::mem::size_of::<InitParams>() == 64);
    assert!(std::mem::size_of::<ExecuteParams>() == 136);
    assert!(std::mem::size_of::<ffx::Resource>() == 0x30);
};

type CreateContext = unsafe extern "C" fn(*mut c_void, *mut *mut c_void) -> i32;
type Init = unsafe extern "C" fn(*mut c_void, *const InitParams) -> i32;
type Execute = unsafe extern "C" fn(*mut c_void, *mut c_void, *const ExecuteParams) -> i32;
type Destroy = unsafe extern "C" fn(*mut c_void) -> i32;
type SetVelocityScale = unsafe extern "C" fn(*mut c_void, f32, f32) -> i32;
type GetVersion = unsafe extern "C" fn(*mut Version) -> i32;

struct Api {
    create: CreateContext,
    init: Init,
    execute: Execute,
    destroy: Destroy,
    velocity_scale: SetVelocityScale,
}

static API: OnceLock<Api> = OnceLock::new();
static VERSION: OnceLock<String> = OnceLock::new();
static ANSWER: OnceLock<Result<String, String>> = OnceLock::new();

/// Where the XeSS runtime (`libxess.dll`) and its neighbors are looked for:
/// `LARP_XESS_PATH`, else `xess\` beside the program, else the launcher's
/// download folder (`%LOCALAPPDATA%\JoshuaLauncher\xess`).
fn find_library() -> Result<(String, String), String> {
    let named = std::env::var("LARP_XESS_PATH")
        .ok()
        .map(|v| v.trim().trim_end_matches(['\\', '/']).to_owned())
        .filter(|v| !v.is_empty());
    let mut candidates: Vec<String> = Vec::new();
    if let Some(folder) = named {
        candidates.push(folder);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("xess").display().to_string());
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(
            std::path::Path::new(&local)
                .join("JoshuaLauncher")
                .join("xess")
                .display()
                .to_string(),
        );
    }
    for folder in &candidates {
        let dll = format!(r"{folder}\libxess.dll");
        if std::path::Path::new(&dll).is_file() {
            return Ok((folder.clone(), dll));
        }
    }
    Err(format!(
        "no libxess.dll in {}",
        candidates.join(", ")
    ))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn result_text(code: i32) -> &'static str {
    match code {
        0 => "SUCCESS",
        1 => "WARNING_NONEXISTING_FOLDER",
        2 => "WARNING_OLD_DRIVER",
        -1 => "ERROR_UNSUPPORTED_DEVICE",
        -2 => "ERROR_UNSUPPORTED_DRIVER",
        -3 => "ERROR_UNINITIALIZED",
        -4 => "ERROR_INVALID_ARGUMENT",
        -5 => "ERROR_DEVICE_OUT_OF_MEMORY",
        -6 => "ERROR_DEVICE",
        -7 => "ERROR_NOT_IMPLEMENTED",
        -8 => "ERROR_INVALID_CONTEXT",
        -9 => "ERROR_OPERATION_IN_PROGRESS",
        -10 => "ERROR_UNSUPPORTED",
        -11 => "ERROR_CANT_LOAD_LIBRARY",
        -12 => "ERROR_WRONG_CALL_ORDER",
        _ => "ERROR_UNKNOWN",
    }
}

fn once_failed(what: &str, code: i32) {
    FAILED.fetch_add(1, Relaxed);
    static SAID: AtomicU64 = AtomicU64::new(0);
    if SAID.fetch_add(1, Relaxed) < 3 {
        tracing::error!(
            what,
            code,
            result = result_text(code),
            "XeSS: a call failed; the title's upscaled picture is not written (said 3 times at most; counted)"
        );
    }
}

/// Loads `libxess.dll` once, after the host device exists (`run`'s upscaler
/// setup). Ok: the line to print; Err: why it is not there. Calling again
/// returns the first answer.
pub fn prepare() -> Result<String, String> {
    ANSWER
        .get_or_init(|| {
            use windows_sys::Win32::System::LibraryLoader::{
                GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW,
            };
            crate::host::host().ok_or("no host D3D12 device")?;
            let (_folder, path) = find_library()?;
            let w = wide(&path);
            // SAFETY: a terminated path; the altered search finds libraries
            // beside libxess.dll.
            let module = unsafe {
                LoadLibraryExW(w.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH)
            };
            if module.is_null() {
                return Err(format!("{path} could not be loaded"));
            }
            let export = |name: &std::ffi::CStr| {
                // SAFETY: a loaded module and a terminated name.
                unsafe { GetProcAddress(module, name.as_ptr().cast()) }
                    .map(|f| f as usize)
                    .ok_or_else(|| format!("libxess.dll has no {}", name.to_string_lossy()))
            };
            let create = export(c"xessD3D12CreateContext")?;
            let init = export(c"xessD3D12Init")?;
            let execute = export(c"xessD3D12Execute")?;
            let destroy = export(c"xessDestroyContext")?;
            let velocity_scale = export(c"xessSetVelocityScale")?;
            // SAFETY: the exported functions, of the signatures in `xess.h`
            // and `xess_d3d12.h`.
            let api = unsafe {
                Api {
                    create: std::mem::transmute::<usize, CreateContext>(create),
                    init: std::mem::transmute::<usize, Init>(init),
                    execute: std::mem::transmute::<usize, Execute>(execute),
                    destroy: std::mem::transmute::<usize, Destroy>(destroy),
                    velocity_scale: std::mem::transmute::<usize, SetVelocityScale>(velocity_scale),
                }
            };
            let mut version = Version::default();
            let mut version_text = "?".to_owned();
            if let Ok(get_version) = export(c"xessGetVersion") {
                // SAFETY: the export writes our version struct.
                let get: GetVersion = unsafe { std::mem::transmute::<usize, GetVersion>(get_version) };
                if unsafe { get(&mut version) } == OK {
                    version_text = format!("{}.{}.{}", version.major, version.minor, version.patch);
                }
            }
            let _ = VERSION.set(version_text.clone());
            let _ = API.set(api);
            Ok(format!("Intel XeSS {version_text} ({path})"))
        })
        .clone()
}

/// Whether `prepare` loaded the runtime.
pub fn ready() -> bool {
    API.get().is_some()
}

/// The loaded `libxess.dll` version, when it loaded.
pub fn version() -> Option<&'static str> {
    VERSION.get().map(String::as_str)
}

/// Since the start: contexts made and refused; since the last report:
/// dispatches recorded, failed and with nothing recorded.
static CREATED: AtomicU64 = AtomicU64::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);
static EVALUATED: AtomicU64 = AtomicU64::new(0);
static FAILED: AtomicU64 = AtomicU64::new(0);
static SKIPPED: AtomicU64 = AtomicU64::new(0);

struct Runtime {
    state: Mutex<State>,
}

struct State {
    handle: usize,
    /// Output size the context was initialised for.
    output: [u32; 2],
    initialized: bool,
}

// SAFETY: the XeSS handle is a plain pointer, used under the state lock; a
// context is not called from two lists at once (the title's render thread).
unsafe impl Send for Runtime {}
unsafe impl Sync for Runtime {}

impl Drop for Runtime {
    fn drop(&mut self) {
        let state = self.state.get_mut().unwrap_or_else(|e| e.into_inner());
        if state.handle != 0
            && let Some(api) = API.get()
        {
            // SAFETY: a context this runtime made; the title destroys it once
            // and command lists hold a share of the runtime until they ran.
            let code = unsafe { (api.destroy)(state.handle as *mut c_void) };
            if code != OK {
                tracing::warn!(code, result = result_text(code), "XeSS: a context could not be destroyed");
            }
            state.handle = 0;
        }
    }
}

/// The XeSS side of a context the title made.
pub(crate) struct Context {
    runtime: Option<Arc<Runtime>>,
}

/// The title's `ffxCreateContextDescUpscale` made on XeSS: a context of the
/// device, initialised on the first dispatch.
pub(crate) fn create(_desc: *const u8) -> (Context, u32) {
    let refused = |why: &str, code: u32| {
        REFUSED.fetch_add(1, Relaxed);
        tracing::error!(
            code,
            "XeSS: the title's upscaler context was not made: {why}; its dispatches record nothing and the output keeps what it had"
        );
        (Context { runtime: None }, code)
    };
    let Some(api) = API.get() else {
        return refused("no Intel XeSS runtime", ffx::ERROR);
    };
    let Some(host) = crate::host::host() else {
        return refused("no host device", ffx::ERROR);
    };
    let mut handle: *mut c_void = std::ptr::null_mut();
    // SAFETY: the export, the live host device and our out pointer.
    let code = unsafe { (api.create)(host.device.as_raw(), &mut handle) };
    if code != OK || handle.is_null() {
        return refused(result_text(code), ffx::ERROR);
    }
    CREATED.fetch_add(1, Relaxed);
    tracing::info!("XeSS: the title's upscaler context made");
    (
        Context {
            runtime: Some(Arc::new(Runtime {
                state: Mutex::new(State {
                    handle: handle as usize,
                    output: [0, 0],
                    initialized: false,
                }),
            })),
        },
        ffx::OK,
    )
}

fn read<T: Copy>(desc: *const u8, offset: usize) -> T {
    // SAFETY: a field of the title's `ffxDispatchDescUpscale`, by the layout
    // of `ffx_upscale.h`.
    unsafe { desc.add(offset).cast::<T>().read_unaligned() }
}

/// `FfxApiResourceState` bits as the legacy D3D12 states (`fsr::legacy_state`).
fn legacy_state(state: u32) -> u32 {
    const MAP: [(u32, u32); 9] = [
        (ffx::STATE_UNORDERED_ACCESS, 0x8),
        (ffx::STATE_COMPUTE_READ, 0x40),
        (1 << 3, 0x80),   // pixel read
        (1 << 4, 0x800),  // copy source
        (1 << 5, 0x400),  // copy destination
        (1 << 6, 0x200),  // indirect argument
        (1 << 8, 0x4),    // render target
        (1 << 9, 0x10),   // depth attachment
        (1 << 0, 0),      // common
    ];
    MAP.iter()
        .filter(|(bit, _)| state & bit != 0)
        .fold(0, |s, (_, legacy)| s | legacy)
}

/// XeSS quality setting for a render-to-output ratio (larp's presets: 1.0,
/// 0.667, 0.58, 0.5, 0.333).
fn quality_setting(render: [u32; 2], output: [u32; 2]) -> i32 {
    let ratio = render[0] as f32 / output[0].max(1) as f32;
    if ratio >= 0.95 {
        QUALITY_AA
    } else if ratio >= 0.63 {
        QUALITY_QUALITY
    } else if ratio >= 0.55 {
        QUALITY_BALANCED
    } else if ratio >= 0.42 {
        QUALITY_PERFORMANCE
    } else {
        QUALITY_ULTRA_PERFORMANCE
    }
}

/// `LARP_XESS_JITTER=negate` flips both jitter axes; `flip_y` flips only Y
/// (for testing a title whose jitter convention differs).
fn jitter_override(jitter: [f32; 2]) -> [f32; 2] {
    let mode = std::env::var("LARP_XESS_JITTER")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    match mode.as_str() {
        "negate" => [-jitter[0], -jitter[1]],
        "flip_y" => [jitter[0], -jitter[1]],
        _ => jitter,
    }
}

fn zeroed_execute() -> ExecuteParams {
    // SAFETY: all fields are plain pointers, floats and integers; zero is a
    // valid empty value for each.
    unsafe { std::mem::zeroed() }
}

fn zeroed_init() -> InitParams {
    // SAFETY: as above.
    unsafe { std::mem::zeroed() }
}

/// `ffxDispatch` on a XeSS context: the title's inputs passed to
/// `xessD3D12Execute` where the dispatch stands, with the layer's sharpening
/// and the frame's depth and motion vectors given to frame generation.
pub(crate) fn dispatch(ctx: &Context, ctx_flags: u32, desc: *const u8, title_list: This) -> u32 {
    let _zone = joshua_tracy::zone!("upscaler: XeSS dispatch");
    let Some(runtime) = ctx.runtime.clone() else {
        SKIPPED.fetch_add(1, Relaxed);
        return ffx::ERROR;
    };
    let Some(api) = API.get() else { return ffx::ERROR };
    let Some(device) = crate::host::host().map(|h| h.device.as_raw()) else {
        return ffx::ERROR;
    };
    let resource = |offset: usize| read::<ffx::Resource>(desc, offset);
    // Colour, depth, motion vectors, exposure, output.
    let inputs = [resource(0x18), resource(0x48), resource(0x78), resource(0xA8), resource(0x138)];
    let named = inputs.map(|r| r.resource as This);
    let jitter = jitter_override([read(desc, 0x168), read::<f32>(desc, 0x16C)]);
    let vectors_scale: [f32; 2] = [read(desc, 0x170), read(desc, 0x174)];
    let render: [u32; 2] = [read(desc, 0x178), read(desc, 0x17C)];
    let upscale: [u32; 2] = [read(desc, 0x180), read(desc, 0x184)];
    let pre_exposure: f32 = read(desc, 0x194);
    let reset = read::<u8>(desc, 0x198) != 0;
    let high_res_mv = ctx_flags & FFX_DISPLAY_RESOLUTION_MV != 0;
    const OUTPUT: usize = 4;
    let needs = |i: usize| if i == OUTPUT { ffx::STATE_UNORDERED_ACCESS } else { ffx::STATE_COMPUTE_READ };
    let mut code = ffx::ERROR;
    let mut ran = false;
    let mut shown: *mut c_void = std::ptr::null_mut();
    crate::list::with_state(title_list, |list, state| {
        ran = true;
        let moved: Vec<(usize, u32, u32)> = (0..5)
            .filter(|&i| !named[i].is_null() && crate::resource::host_side(named[i]).is_some())
            .filter(|&i| inputs[i].state & needs(i) == 0)
            .map(|i| (i, legacy_state(inputs[i].state), legacy_state(needs(i))))
            .collect();
        for &(i, from, to) in &moved {
            crate::barriers::title_transition(list, named[i] as usize, u32::MAX, from, to);
        }
        let host: Vec<_> = (0..5)
            .map(|i| {
                if named[i].is_null() {
                    None
                } else if i == OUTPUT {
                    crate::dlss::output_resource(list, named[i])
                } else {
                    crate::dlss::input_resource(list, named[i])
                }
            })
            .collect();
        let mut required = vec![0usize, 2, OUTPUT];
        if !high_res_mv {
            required.push(1);
        }
        let missing: Vec<usize> = required.iter().copied().filter(|&i| host[i].is_none()).collect();
        if missing.is_empty() {
            crate::cardzones::own(list, "layer: upscaler (XeSS)");
            let exposure_tex = host[3].is_some();
            let mut init_flags = 0u32;
            if high_res_mv {
                init_flags |= XESS_INIT_FLAG_HIGH_RES_MV;
            }
            if ctx_flags & FFX_DEPTH_INVERTED != 0 {
                init_flags |= XESS_INIT_FLAG_INVERTED_DEPTH;
            }
            if ctx_flags & FFX_MV_JITTERED != 0 {
                init_flags |= XESS_INIT_FLAG_JITTERED_MV;
            }
            if ctx_flags & FFX_HDR == 0 {
                init_flags |= XESS_INIT_FLAG_LDR_INPUT_COLOR;
            }
            if exposure_tex {
                init_flags |= XESS_INIT_FLAG_EXPOSURE_SCALE_TEXTURE;
            } else if ctx_flags & FFX_AUTO_EXPOSURE != 0 {
                init_flags |= XESS_INIT_FLAG_ENABLE_AUTOEXPOSURE;
            }
            let quality = quality_setting(render, upscale);
            let mut p = zeroed_execute();
            p.color = host[0].map_or(std::ptr::null_mut(), |r| r.as_raw());
            p.depth = host[1].map_or(std::ptr::null_mut(), |r| r.as_raw());
            p.velocity = host[2].map_or(std::ptr::null_mut(), |r| r.as_raw());
            p.exposure_texture = host[3].map_or(std::ptr::null_mut(), |r| r.as_raw());
            p.output = host[OUTPUT].map_or(std::ptr::null_mut(), |r| r.as_raw());
            shown = p.output;
            p.jitter_x = jitter[0];
            p.jitter_y = jitter[1];
            p.exposure_scale = if exposure_tex || ctx_flags & FFX_AUTO_EXPOSURE != 0 {
                1.0
            } else if pre_exposure.is_finite() && pre_exposure > 0.0 {
                pre_exposure
            } else {
                1.0
            };
            p.reset_history = u32::from(reset);
            p.input_width = render[0];
            p.input_height = render[1];
            let mut state = runtime.state.lock().unwrap_or_else(|e| e.into_inner());
            let mut ready = true;
            if !state.initialized || state.output != upscale {
                if state.initialized {
                    // Output size changed: make the context again rather than
                    // re-initialising an old one.
                    // SAFETY: a context of ours.
                    let old = unsafe { (api.destroy)(state.handle as *mut c_void) };
                    if old != OK {
                        tracing::warn!(code = old, "XeSS: could not destroy the old context on resize");
                    }
                    state.initialized = false;
                    state.handle = 0;
                }
                if state.handle == 0 {
                    let mut handle: *mut c_void = std::ptr::null_mut();
                    // SAFETY: the export, the live host device and our out pointer.
                    let made = unsafe { (api.create)(device, &mut handle) };
                    if made != OK || handle.is_null() {
                        once_failed("creating a context for a new output size", made);
                        ready = false;
                    } else {
                        state.handle = handle as usize;
                    }
                }
                if ready {
                    let mut init = zeroed_init();
                    init.output_resolution = Dims { x: upscale[0], y: upscale[1] };
                    init.quality_setting = quality;
                    init.init_flags = init_flags;
                    // SAFETY: a context of ours and our init description.
                    let made = unsafe { (api.init)(state.handle as *mut c_void, &init) };
                    if made != OK {
                        once_failed("initialising a context", made);
                        ready = false;
                    } else {
                        state.initialized = true;
                        state.output = upscale;
                        tracing::info!(
                            output = format_args!("{}x{}", upscale[0], upscale[1]),
                            render = format_args!("{}x{}", render[0], render[1]),
                            quality,
                            flags = format_args!("{init_flags:#x}"),
                            "XeSS: context initialised"
                        );
                    }
                }
            }
            if ready {
                // The title's motion vectors are scaled to pixels by its own
                // scale; XeSS takes pixels.
                let sx = if vectors_scale[0] == 0.0 { 1.0 } else { vectors_scale[0] };
                let sy = if vectors_scale[1] == 0.0 { 1.0 } else { vectors_scale[1] };
                // SAFETY: an initialised context of ours.
                let vs = unsafe { (api.velocity_scale)(state.handle as *mut c_void, sx, sy) };
                if vs != OK {
                    static SAID: AtomicU64 = AtomicU64::new(0);
                    if SAID.fetch_add(1, Relaxed) == 0 {
                        tracing::warn!(code = vs, result = result_text(vs), "XeSS: velocity scale not taken");
                    }
                }
                let list_raw = list.list.as_raw();
                // SAFETY: an initialised context, an open host list and live
                // host resources in the states XeSS asks for.
                let result = unsafe { (api.execute)(state.handle as *mut c_void, list_raw, &p) };
                if result != OK {
                    once_failed("dispatching", result);
                } else {
                    code = ffx::OK;
                }
            }
        } else {
            SKIPPED.fetch_add(1, Relaxed);
            static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !SAID.swap(true, Relaxed) {
                tracing::warn!(
                    missing = ?missing,
                    "XeSS: a dispatch recorded nothing; a required input or the output has no host copy (colour, depth, motion vectors, output)"
                );
            }
        }
        for &(i, from, to) in &moved {
            crate::barriers::title_transition(list, named[i] as usize, u32::MAX, to, from);
        }
        if code != ffx::OK {
            return;
        }
        // XeSS may leave heaps, root signature or a pipeline of its own set.
        state.after_foreign(list);
        // The list's run needs the context: destroyed only after it.
        list.hold(Box::new(runtime.clone()));
        EVALUATED.fetch_add(1, Relaxed);
        crate::sharpen::record(list, state, shown, ctx_flags & FFX_HDR != 0);
        crate::dlssfg::dispatched(
            list,
            title_list,
            &crate::dlssfg::Dispatched {
                depth: named[1],
                vectors: named[2],
                render,
                upscale,
                vectors_scale,
                jitter,
                reset,
                planes: [read(desc, 0x19C), read(desc, 0x1A0)],
                fov: read(desc, 0x1A4),
                depth_inverted: ctx_flags & FFX_DEPTH_INVERTED != 0,
                vectors_jittered: ctx_flags & FFX_MV_JITTERED != 0,
                vectors_at_output: high_res_mv,
            },
        );
    });
    if !ran {
        SKIPPED.fetch_add(1, Relaxed);
    }
    code
}

/// The XeSS part of the upscaler's report line (diagnostics builds).
#[cfg(feature = "diagnostics")]
pub(crate) fn report(frames: f64) -> String {
    let per = |v: &AtomicU64| v.swap(0, Relaxed) as f64 / frames;
    format!(
        "XeSS {:.2} dispatched, {:.2} failed, {:.2} with nothing recorded; since the start {} contexts made, {} refused",
        per(&EVALUATED),
        per(&FAILED),
        per(&SKIPPED),
        CREATED.load(Relaxed),
        REFUSED.load(Relaxed),
    )
}

#[cfg(test)]
mod tests {
    use super::{quality_setting, QUALITY_AA, QUALITY_BALANCED, QUALITY_PERFORMANCE, QUALITY_QUALITY, QUALITY_ULTRA_PERFORMANCE};

    #[test]
    fn quality_matches_the_chosen_scale() {
        let out = [2560, 1440];
        assert_eq!(quality_setting([2560, 1440], out), QUALITY_AA);
        assert_eq!(quality_setting([1712, 960], out), QUALITY_QUALITY);
        assert_eq!(quality_setting([1488, 832], out), QUALITY_BALANCED);
        assert_eq!(quality_setting([1280, 720], out), QUALITY_PERFORMANCE);
        assert_eq!(quality_setting([848, 480], out), QUALITY_ULTRA_PERFORMANCE);
    }
}
