//! ANR FG (Apex Neural Rendering): pictures between the engine's made by a small neural network, on a card of any maker.
//!
//! It is a library of its maker's, which this program does not bring: AURA's launcher puts it into the folder `anr`, from the maker's own release. It
//! answers as a DLSS-G provider of NVIDIA's NGX does (`NVSDK_NGX_D3D12_*`); without NGX's core there is nobody to make the parameters it reads, so
//! [`Values`] is ours. It is given what DLSS's is given ([`super::dlssg`]) but for two things: movements are scaled to pixels, and its work runs
//! behind the list that asks for it, so what it reads and writes has to stay as it lies until then: whoever records turns it back in a later list.
use std::collections::HashMap;
use std::ffi::{CStr, c_void};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

use super::dlss::{Create, Evaluate, ONE, Params, held, well};
use super::dlssg::For;
use super::generate::{self, Generator, Inputs, View, single};

/// The most pictures to a frame.
const MOST: u32 = generate::MOST;
const PART: &str = "nvngx_dlssg.dll";
const MISSING: &str = "ANR FG is not installed (the launcher's home page downloads it)";

/// `NVSDK_NGX_Feature_FrameGeneration`.
const FEATURE: i32 = 11;
/// `NVSDK_NGX_Version_API`.
const VERSION: u32 = 0x15;
/// `NVSDK_NGX_Result_FAIL_UnsupportedParameter`.
const NOT_THERE: u32 = 0xBAD0_0010;

type InitExt = unsafe extern "C" fn(app: u64, data: *const u16, device: *mut c_void, version: u32, params: *const c_void) -> u32;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    Whole(i64),
    Real(f64),
    Pointer(usize),
}

/// `NVSDK_NGX_Parameter`: its table first, as a C++ object.
#[repr(C)]
struct Values {
    table: *const [usize; 17],
    held: Mutex<HashMap<Vec<u8>, Value>>,
}

impl Values {
    fn new() -> Box<Values> {
        Box::new(Values { table: &TABLE.0, held: Mutex::default() })
    }

    fn set(&self, name: &CStr, value: Value) {
        self.held.lock().unwrap_or_else(|e| e.into_inner()).insert(name.to_bytes().to_vec(), value);
    }

    fn whole(&self, name: &CStr, value: u32) {
        self.set(name, Value::Whole(i64::from(value)));
    }

    fn real(&self, name: &CStr, value: f32) {
        self.set(name, Value::Real(f64::from(value)));
    }

    fn resource(&self, name: &CStr, value: Option<&ID3D12Resource>) {
        self.set(name, Value::Pointer(value.map_or(0, |r| r.as_raw() as usize)));
    }

    fn as_params(&self) -> *mut Params {
        std::ptr::from_ref(self).cast_mut().cast()
    }
}

/// What the library asked for and did not find, for a test's or a trace's eyes.
fn missed(name: &[u8]) {
    static SAID: Mutex<Option<std::collections::HashSet<Vec<u8>>>> = Mutex::new(None);
    if SAID.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(name.to_vec()) {
        tracing::debug!(name = %String::from_utf8_lossy(name), "ANR frame generation: a parameter not given");
    }
}

macro_rules! setter {
    ($name:ident, $kind:ty, $value:ident => $make:expr) => {
        unsafe extern "C" fn $name(this: *const Values, name: *const i8, $value: $kind) {
            // SAFETY: the library gives back our own object and a terminated name.
            unsafe { (*this).set(CStr::from_ptr(name.cast()), $make) };
        }
    };
}

macro_rules! getter {
    ($name:ident, $kind:ty, $value:ident => $make:expr) => {
        unsafe extern "C" fn $name(this: *const Values, name: *const i8, out: *mut $kind) -> u32 {
            // SAFETY: as the setters; `out` is for one value of the overload's kind.
            unsafe {
                let name = CStr::from_ptr(name.cast()).to_bytes();
                let found = (*this).held.lock().unwrap_or_else(|e| e.into_inner()).get(name).copied();
                let Some($value) = found else {
                    missed(name);
                    return NOT_THERE;
                };
                out.write($make);
            }
            1
        }
    };
}

impl Value {
    fn as_whole(self) -> i64 {
        match self {
            Value::Whole(v) => v,
            Value::Real(v) => v as i64,
            Value::Pointer(v) => v as i64,
        }
    }

    fn as_real(self) -> f64 {
        match self {
            Value::Real(v) => v,
            other => other.as_whole() as f64,
        }
    }

    fn as_pointer(self) -> *mut c_void {
        match self {
            Value::Pointer(v) => v as *mut c_void,
            _ => std::ptr::null_mut(),
        }
    }
}

setter!(set_pointer, *mut c_void, v => Value::Pointer(v as usize));
setter!(set_i32, i32, v => Value::Whole(i64::from(v)));
setter!(set_u32, u32, v => Value::Whole(i64::from(v)));
setter!(set_f64, f64, v => Value::Real(v));
setter!(set_f32, f32, v => Value::Real(f64::from(v)));
setter!(set_u64, u64, v => Value::Whole(v as i64));
getter!(get_pointer, *mut c_void, v => v.as_pointer());
getter!(get_i32, i32, v => v.as_whole() as i32);
getter!(get_u32, u32, v => v.as_whole() as u32);
getter!(get_f64, f64, v => v.as_real());
getter!(get_f32, f32, v => v.as_real() as f32);
getter!(get_u64, u64, v => v.as_whole() as u64);

unsafe extern "C" fn reset(this: *const Values) {
    // SAFETY: our own object.
    unsafe { (*this).held.lock().unwrap_or_else(|e| e.into_inner()).clear() };
}

/// The object's functions, each name's overloads in the reverse of their declared order, as MSVC lays them out
/// ([`super::dlss`]'s `slot`).
struct Table([usize; 17]);
static TABLE: std::sync::LazyLock<Table> = std::sync::LazyLock::new(|| {
    Table([
        set_pointer as *const () as usize,
        set_pointer as *const () as usize,
        set_pointer as *const () as usize,
        set_i32 as *const () as usize,
        set_u32 as *const () as usize,
        set_f64 as *const () as usize,
        set_f32 as *const () as usize,
        set_u64 as *const () as usize,
        get_pointer as *const () as usize,
        get_pointer as *const () as usize,
        get_pointer as *const () as usize,
        get_i32 as *const () as usize,
        get_u32 as *const () as usize,
        get_f64 as *const () as usize,
        get_f32 as *const () as usize,
        get_u64 as *const () as usize,
        reset as *const () as usize,
    ])
});

struct Library {
    init: InitExt,
    create: Create,
    evaluate: Evaluate,
    folder: PathBuf,
}

/// The library, loaded once; or why it is not there.
fn library() -> Result<&'static Library, String> {
    static LIBRARY: OnceLock<Result<Library, String>> = OnceLock::new();
    LIBRARY.get_or_init(load).as_ref().map_err(Clone::clone)
}

/// The folder with it: the one `DARNER_ANR_PATH` names, or `anr` beside this program or beside the one that started it, a folder above.
fn folder() -> Option<PathBuf> {
    let named = std::env::var_os("DARNER_ANR_PATH").filter(|p| !p.is_empty()).map(PathBuf::from);
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(PathBuf::from)).into_iter().chain(crate::mods::darners_folder()).map(|f| f.join("anr"));
    named.into_iter().chain(beside).find(|f| f.join(PART).is_file())
}

/// Says whether it can be had. Nothing of it is loaded before it is chosen: it follows the card's queues from then on.
pub(super) fn install() {
    let there = folder().map(|_| MOST).ok_or_else(|| MISSING.to_owned());
    generate::offered(Generator::Anr, there);
}

fn load() -> Result<Library, String> {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
    use windows::core::{HSTRING, PCSTR};
    let folder = folder().ok_or(MISSING)?;
    let path = folder.join(PART);
    // SAFETY: an absolute path; its own folder is searched for what it needs.
    let module = unsafe { LoadLibraryExW(&HSTRING::from(path.as_os_str()), None, LOAD_WITH_ALTERED_SEARCH_PATH) }.map_err(|e| format!("{}: {e}", path.display()))?;
    let export = |name: &CStr| {
        // SAFETY: a library that stays, a text with an end.
        unsafe { GetProcAddress(module, PCSTR(name.as_ptr().cast())) }.map(|f| f as usize).ok_or_else(|| format!("no {} in it", name.to_string_lossy()))
    };
    // SAFETY: the library's exports, of these signatures (`nvsdk_ngx.h`).
    unsafe {
        Ok(Library {
            init: std::mem::transmute::<usize, InitExt>(export(c"NVSDK_NGX_D3D12_Init_Ext")?),
            create: std::mem::transmute::<usize, Create>(export(c"NVSDK_NGX_D3D12_CreateFeature")?),
            evaluate: std::mem::transmute::<usize, Evaluate>(export(c"NVSDK_NGX_D3D12_EvaluateFeature")?),
            folder,
        })
    }
}

/// Made for one size of picture. It stays for as long as the program runs, and the next that asks for the same size has it again: the library reads
/// what it let go when another is made after `NVSDK_NGX_D3D12_ReleaseFeature`, and falls (4 of 10 runs of the test).
#[derive(Clone, Copy)]
pub(super) struct Feature {
    library: &'static Library,
    handle: *mut c_void,
    values: &'static Values,
    of: For,
}

// SAFETY: the handle is used under [`ONE`], and the values are behind a lock.
unsafe impl Send for Feature {}
// SAFETY: as above.
unsafe impl Sync for Feature {}

impl Feature {
    /// `list` is open: the library may record its first uploads there.
    pub(super) fn new(device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, of: For) -> Result<Feature, String> {
        static MADE: Mutex<Vec<Feature>> = Mutex::new(Vec::new());
        let library = library()?;
        let _one = held(&ONE);
        let mut all = MADE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(feature) = all.iter().find(|f| f.of == of) {
            return Ok(*feature);
        }
        static STARTED: OnceLock<u32> = OnceLock::new();
        let values: &'static Values = Box::leak(Values::new());
        let started = *STARTED.get_or_init(|| {
            let data = windows::core::HSTRING::from(library.folder.as_os_str());
            // SAFETY: a path with an end, the live device, and a map that stays.
            unsafe { (library.init)(0, data.as_ptr(), device.as_raw(), VERSION, values.as_params().cast()) }
        });
        if !well(started) {
            return Err(format!("ANR FG does not start on this card ({started:#x})"));
        }
        for (name, value) in [
            (c"CreationNodeMask", 1),
            (c"VisibilityNodeMask", 1),
            (c"Width", of.size[0]),
            (c"Height", of.size[1]),
            (c"DLSSG.BackbufferFormat", of.format.0 as u32),
            (c"DLSSG.InternalWidth", of.render[0]),
            (c"DLSSG.InternalHeight", of.render[1]),
            (c"DLSSG.DynamicResolution", 0),
        ] {
            values.whole(name, value);
        }
        let mut handle = std::ptr::null_mut();
        // SAFETY: an open list, our live map and room for the handle.
        let said = unsafe { (library.create)(list.as_raw(), FEATURE, values.as_params(), &mut handle) };
        if !well(said) || handle.is_null() {
            return Err(format!("ANR FG refuses {of:?} ({said:#x})"));
        }
        tracing::info!("frame generation: ANR FG's is made for {of:?}, from {}", library.folder.display());
        let feature = Feature { library, handle, values, of };
        all.push(feature);
        Ok(feature)
    }
}

/// What the picture between two frames is made of.
pub(super) struct Work<'a> {
    pub(super) feature: &'a Feature,
    pub(super) picture: &'a ID3D12Resource,
    pub(super) into: &'a [ID3D12Resource],
    pub(super) inputs: &'a Inputs,
    pub(super) view: &'a View,
    pub(super) earlier: &'a View,
    pub(super) reset: bool,
    pub(super) bright: bool,
}

impl Work<'_> {
    /// # Safety
    /// `list` is open; what is read lies for shaders to read and `into` for them to write, and all of it stays so, and lives, until the card is
    /// through with the list and what the library puts behind it.
    pub(super) unsafe fn record(&self, list: &ID3D12GraphicsCommandList7) -> Result<(), String> {
        let (v, said, view) = (&self.feature.values, &self.inputs.said, self.view);
        for (name, texture) in [
            (c"DLSSG.Backbuffer", Some(self.picture)),
            (c"DLSSG.Depth", Some(&self.inputs.copies.depth)),
            (c"DLSSG.MVecs", Some(&self.inputs.copies.vectors)),
            (c"DLSSG.HUDLess", None),
            (c"DLSSG.UI", None),
            (c"DLSSG.OutputReal", None),
        ] {
            v.resource(name, texture);
        }
        let (to_clip, from_clip) = (single(&view.to_clip), single(&view.from_clip));
        let (to_earlier, from_earlier) = (single(&view.to(self.earlier)), single(&self.earlier.to(view)));
        for (name, matrix) in [
            (c"DLSSG.CameraViewToClip", &to_clip),
            (c"DLSSG.ClipToCameraView", &from_clip),
            (c"DLSSG.ClipToPrevClip", &to_earlier),
            (c"DLSSG.PrevClipToClip", &from_earlier),
        ] {
            v.set(name, Value::Pointer(matrix.as_ptr() as usize));
        }
        for (name, value) in [
            (c"DLSSG.MultiFrameCount", self.into.len() as u32),
            (c"DLSSG.DepthInverted", said.inverted.into()),
            (c"DLSSG.CameraMotionIncluded", 1),
            (c"DLSSG.ColorBuffersHDR", self.bright.into()),
            (c"DLSSG.NotRenderingGameFrames", 0),
            (c"DLSSG.OrthoProjection", 0),
            (c"DLSSG.BackbufferSubrectBaseX", 0),
            (c"DLSSG.BackbufferSubrectBaseY", 0),
            (c"DLSSG.BackbufferSubrectWidth", self.feature.of.size[0]),
            (c"DLSSG.BackbufferSubrectHeight", self.feature.of.size[1]),
            (c"DLSSG.DepthSubrectBaseX", 0),
            (c"DLSSG.DepthSubrectBaseY", 0),
            (c"DLSSG.DepthSubrectWidth", said.render[0]),
            (c"DLSSG.DepthSubrectHeight", said.render[1]),
            (c"DLSSG.MVecsSubrectBaseX", 0),
            (c"DLSSG.MVecsSubrectBaseY", 0),
            (c"DLSSG.MVecsSubrectWidth", said.vectors_size[0]),
            (c"DLSSG.MVecsSubrectHeight", said.vectors_size[1]),
        ] {
            v.whole(name, value);
        }
        let or_one = |v: f32| if v == 0.0 { 1.0 } else { v };
        let [right, up, forward, at] = view.axes();
        for (name, value) in [
            (c"DLSSG.MvecScaleX", or_one(said.vectors_scale[0])),
            (c"DLSSG.MvecScaleY", or_one(said.vectors_scale[1])),
            (c"DLSSG.JitterOffsetX", said.jitter[0]),
            (c"DLSSG.JitterOffsetY", said.jitter[1]),
            (c"DLSSG.CameraNear", view.near),
            (c"DLSSG.CameraFar", view.far),
            (c"DLSSG.CameraFOV", view.fov),
            (c"DLSSG.CameraAspectRatio", view.aspect),
            (c"DLSSG.CameraPosX", at[0]),
            (c"DLSSG.CameraPosY", at[1]),
            (c"DLSSG.CameraPosZ", at[2]),
            (c"DLSSG.CameraRightX", right[0]),
            (c"DLSSG.CameraRightY", right[1]),
            (c"DLSSG.CameraRightZ", right[2]),
            (c"DLSSG.CameraUpX", up[0]),
            (c"DLSSG.CameraUpY", up[1]),
            (c"DLSSG.CameraUpZ", up[2]),
            (c"DLSSG.CameraFwdX", forward[0]),
            (c"DLSSG.CameraFwdY", forward[1]),
            (c"DLSSG.CameraFwdZ", forward[2]),
        ] {
            v.real(name, value);
        }
        let _one = held(&ONE);
        for (i, into) in (1..).zip(self.into) {
            v.resource(c"DLSSG.OutputInterpolated", Some(into));
            v.whole(c"DLSSG.MultiFrameIndex", i);
            v.whole(c"DLSSG.Reset", u32::from(self.reset && i == 1));
            // SAFETY: the caller's; the matrices live until the call returns.
            let went = unsafe { (self.feature.library.evaluate)(list.as_raw(), self.feature.handle, v.as_params(), std::ptr::null()) };
            if !well(went) {
                return Err(format!("ANR FG refuses picture {i} of {} ({went:#x})", self.into.len()));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "anr_tests.rs"]
mod tests;
