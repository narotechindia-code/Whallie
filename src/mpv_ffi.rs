//! Dynamic FFI bindings for `libmpv-2.dll` (verified against mpv client API 2.7 & render.h).

#![allow(non_camel_case_types, dead_code)]

use libloading::{Library, Symbol};
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_double, c_int, c_ulong, c_void};
use std::path::Path;

pub enum mpv_handle {}
pub enum mpv_render_context {}

pub const MPV_FORMAT_NONE: c_int = 0;
pub const MPV_FORMAT_STRING: c_int = 1;
pub const MPV_FORMAT_FLAG: c_int = 3;
pub const MPV_FORMAT_INT64: c_int = 4;
pub const MPV_FORMAT_DOUBLE: c_int = 5;

pub const MPV_EVENT_NONE: c_int = 0;
pub const MPV_EVENT_SHUTDOWN: c_int = 1;
pub const MPV_EVENT_START_FILE: c_int = 6;
pub const MPV_EVENT_END_FILE: c_int = 7;
pub const MPV_EVENT_FILE_LOADED: c_int = 8;
pub const MPV_EVENT_VIDEO_RECONFIG: c_int = 17;
pub const MPV_EVENT_PLAYBACK_RESTART: c_int = 21;

pub const MPV_RENDER_PARAM_INVALID: c_int = 0;
pub const MPV_RENDER_PARAM_API_TYPE: c_int = 1;
pub const MPV_RENDER_PARAM_SW_SIZE: c_int = 17;
pub const MPV_RENDER_PARAM_SW_FORMAT: c_int = 18;
pub const MPV_RENDER_PARAM_SW_STRIDE: c_int = 19;
pub const MPV_RENDER_PARAM_SW_POINTER: c_int = 20;

pub const MPV_RENDER_UPDATE_FRAME: u64 = 1;

#[repr(C)]
pub struct mpv_event {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct mpv_render_param {
    pub param_type: c_int,
    pub data: *mut c_void,
}

pub type mpv_render_update_fn = Option<unsafe extern "C" fn(ctx: *mut c_void)>;

type FnClientApiVersion = unsafe extern "C" fn() -> c_ulong;
type FnCreate = unsafe extern "C" fn() -> *mut mpv_handle;
type FnInitialize = unsafe extern "C" fn(*mut mpv_handle) -> c_int;
type FnTerminateDestroy = unsafe extern "C" fn(*mut mpv_handle);
type FnSetOptionString = unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
type FnCommand = unsafe extern "C" fn(*mut mpv_handle, *const *const c_char) -> c_int;
type FnSetPropertyString = unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
type FnSetProperty = unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int;
type FnGetProperty = unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int;
type FnGetPropertyString = unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> *mut c_char;
type FnFree = unsafe extern "C" fn(*mut c_void);
type FnWaitEvent = unsafe extern "C" fn(*mut mpv_handle, c_double) -> *mut mpv_event;
type FnRenderContextCreate =
    unsafe extern "C" fn(*mut *mut mpv_render_context, *mut mpv_handle, *mut mpv_render_param) -> c_int;
type FnRenderContextSetUpdateCallback =
    unsafe extern "C" fn(*mut mpv_render_context, mpv_render_update_fn, *mut c_void);
type FnRenderContextUpdate = unsafe extern "C" fn(*mut mpv_render_context) -> u64;
type FnRenderContextRender =
    unsafe extern "C" fn(*mut mpv_render_context, *mut mpv_render_param) -> c_int;
type FnRenderContextFree = unsafe extern "C" fn(*mut mpv_render_context);

pub struct MpvLib {
    _lib: Library,
    api_version: FnClientApiVersion,
    create: FnCreate,
    initialize: FnInitialize,
    terminate_destroy: FnTerminateDestroy,
    set_option_string: FnSetOptionString,
    command: FnCommand,
    set_property_string: FnSetPropertyString,
    set_property: FnSetProperty,
    get_property: FnGetProperty,
    get_property_string: FnGetPropertyString,
    free: FnFree,
    wait_event: FnWaitEvent,
    render_create: FnRenderContextCreate,
    render_set_update_cb: FnRenderContextSetUpdateCallback,
    render_update: FnRenderContextUpdate,
    render_render: FnRenderContextRender,
    render_free: FnRenderContextFree,
}

unsafe impl Send for MpvLib {}
unsafe impl Sync for MpvLib {}

impl MpvLib {
    pub fn load(dll_path: &Path) -> Result<Self, String> {
        unsafe {
            let lib = Library::new(dll_path)
                .map_err(|e| format!("Failed to load {}: {}", dll_path.display(), e))?;
            macro_rules! sym {
                ($name:literal, $ty:ty) => {{
                    let s: Symbol<$ty> = lib
                        .get($name)
                        .map_err(|e| format!("Missing mpv symbol {:?}: {}", $name, e))?;
                    *s
                }};
            }
            Ok(Self {
                api_version: sym!(b"mpv_client_api_version\0", FnClientApiVersion),
                create: sym!(b"mpv_create\0", FnCreate),
                initialize: sym!(b"mpv_initialize\0", FnInitialize),
                terminate_destroy: sym!(b"mpv_terminate_destroy\0", FnTerminateDestroy),
                set_option_string: sym!(b"mpv_set_option_string\0", FnSetOptionString),
                command: sym!(b"mpv_command\0", FnCommand),
                set_property_string: sym!(b"mpv_set_property_string\0", FnSetPropertyString),
                set_property: sym!(b"mpv_set_property\0", FnSetProperty),
                get_property: sym!(b"mpv_get_property\0", FnGetProperty),
                get_property_string: sym!(b"mpv_get_property_string\0", FnGetPropertyString),
                free: sym!(b"mpv_free\0", FnFree),
                wait_event: sym!(b"mpv_wait_event\0", FnWaitEvent),
                render_create: sym!(b"mpv_render_context_create\0", FnRenderContextCreate),
                render_set_update_cb: sym!(
                    b"mpv_render_context_set_update_callback\0",
                    FnRenderContextSetUpdateCallback
                ),
                render_update: sym!(b"mpv_render_context_update\0", FnRenderContextUpdate),
                render_render: sym!(b"mpv_render_context_render\0", FnRenderContextRender),
                render_free: sym!(b"mpv_render_context_free\0", FnRenderContextFree),
                _lib: lib,
            })
        }
    }

    pub fn version_string(&self) -> String {
        let v = unsafe { (self.api_version)() };
        format!("{}.{}", v >> 16, v & 0xFFFF)
    }
}

pub struct MpvInstance {
    lib: MpvLib,
    handle: *mut mpv_handle,
    render: *mut mpv_render_context,
}

unsafe impl Send for MpvInstance {}

impl MpvInstance {
    pub fn new(dll_path: &Path, hwdec: &str) -> Result<Self, String> {
        let lib = MpvLib::load(dll_path)?;
        let handle = unsafe { (lib.create)() };
        if handle.is_null() {
            return Err("mpv_create() returned null".into());
        }
        let inst = Self {
            lib,
            handle,
            render: std::ptr::null_mut(),
        };
        inst.set_option_string("vo", "libmpv");
        inst.set_option_string("keep-open", "no");
        inst.set_option_string("hwdec", hwdec);
        inst.set_option_string("input-default-bindings", "no");
        inst.set_option_string("input-vo-keyboard", "no");
        inst.set_option_string("osc", "no");
        inst.set_option_string("osd-level", "0");
        inst.set_option_string("terminal", "no");
        inst.set_option_string("audio-display", "no");
        inst.set_option_string("sub-auto", "fuzzy");
        inst.set_option_string("sub-font", "Poppins");
        inst.set_option_string("volume-max", "150");
        inst.set_option_string("ytdl", "no");

        let rc = unsafe { (inst.lib.initialize)(inst.handle) };
        if rc < 0 {
            return Err(format!("mpv_initialize() failed with error code {}", rc));
        }
        Ok(inst)
    }

    pub fn version_string(&self) -> String {
        self.lib.version_string()
    }

    pub fn init_sw_render(
        &mut self,
        callback: mpv_render_update_fn,
        userdata: *mut c_void,
    ) -> Result<(), String> {
        let api_sw = CString::new("sw").unwrap();
        let mut params = [
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_API_TYPE,
                data: api_sw.as_ptr() as *mut c_void,
            },
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];
        let mut ctx: *mut mpv_render_context = std::ptr::null_mut();
        let rc = unsafe { (self.lib.render_create)(&mut ctx, self.handle, params.as_mut_ptr()) };
        if rc < 0 || ctx.is_null() {
            return Err(format!("mpv_render_context_create(sw) failed: {}", rc));
        }
        self.render = ctx;
        unsafe { (self.lib.render_set_update_cb)(self.render, callback, userdata) };
        Ok(())
    }

    pub fn needs_render(&self) -> bool {
        if self.render.is_null() {
            return false;
        }
        let flags = unsafe { (self.lib.render_update)(self.render) };
        (flags & MPV_RENDER_UPDATE_FRAME) != 0
    }

    pub fn render_rgb0(&self, width: i32, height: i32, buf: &mut [u8]) -> Result<(), String> {
        if self.render.is_null() {
            return Err("render context not initialized".into());
        }
        if width <= 0 || height <= 0 {
            return Ok(());
        }
        let stride: usize = (width as usize) * 4;
        if buf.len() < stride * (height as usize) {
            return Err("video frame buffer too small".into());
        }
        let mut size: [c_int; 2] = [width, height];
        let fmt = CString::new("rgb0").unwrap();
        let mut stride_val = stride;
        let mut params = [
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_SW_SIZE,
                data: size.as_mut_ptr() as *mut c_void,
            },
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_SW_FORMAT,
                data: fmt.as_ptr() as *mut c_void,
            },
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_SW_STRIDE,
                data: (&mut stride_val as *mut usize) as *mut c_void,
            },
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_SW_POINTER,
                data: buf.as_mut_ptr() as *mut c_void,
            },
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];
        let rc = unsafe { (self.lib.render_render)(self.render, params.as_mut_ptr()) };
        if rc < 0 {
            return Err(format!("mpv_render_context_render failed: {}", rc));
        }
        Ok(())
    }

    pub fn set_option_string(&self, name: &str, value: &str) {
        if let (Ok(n), Ok(v)) = (CString::new(name), CString::new(value)) {
            unsafe {
                (self.lib.set_option_string)(self.handle, n.as_ptr(), v.as_ptr());
            }
        }
    }

    pub fn command(&self, args: &[&str]) -> i32 {
        let cstrings: Vec<CString> = args
            .iter()
            .filter_map(|s| CString::new(*s).ok())
            .collect();
        let mut ptrs: Vec<*const c_char> = cstrings.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        unsafe { (self.lib.command)(self.handle, ptrs.as_ptr()) }
    }

    pub fn set_property_string(&self, name: &str, value: &str) {
        if let (Ok(n), Ok(v)) = (CString::new(name), CString::new(value)) {
            unsafe {
                (self.lib.set_property_string)(self.handle, n.as_ptr(), v.as_ptr());
            }
        }
    }

    pub fn set_property_flag(&self, name: &str, val: bool) {
        if let Ok(n) = CString::new(name) {
            let mut f: c_int = if val { 1 } else { 0 };
            unsafe {
                (self.lib.set_property)(
                    self.handle,
                    n.as_ptr(),
                    MPV_FORMAT_FLAG,
                    (&mut f as *mut c_int) as *mut c_void,
                );
            }
        }
    }

    pub fn set_property_double(&self, name: &str, val: f64) {
        if let Ok(n) = CString::new(name) {
            let mut d: c_double = val;
            unsafe {
                (self.lib.set_property)(
                    self.handle,
                    n.as_ptr(),
                    MPV_FORMAT_DOUBLE,
                    (&mut d as *mut c_double) as *mut c_void,
                );
            }
        }
    }

    pub fn set_property_int(&self, name: &str, val: i64) {
        if let Ok(n) = CString::new(name) {
            let mut i = val;
            unsafe {
                (self.lib.set_property)(
                    self.handle,
                    n.as_ptr(),
                    MPV_FORMAT_INT64,
                    (&mut i as *mut i64) as *mut c_void,
                );
            }
        }
    }

    pub fn get_property_double(&self, name: &str) -> Option<f64> {
        let n = CString::new(name).ok()?;
        let mut d: c_double = 0.0;
        let rc = unsafe {
            (self.lib.get_property)(
                self.handle,
                n.as_ptr(),
                MPV_FORMAT_DOUBLE,
                (&mut d as *mut c_double) as *mut c_void,
            )
        };
        if rc >= 0 { Some(d) } else { None }
    }

    pub fn get_property_int(&self, name: &str) -> Option<i64> {
        let n = CString::new(name).ok()?;
        let mut i: i64 = 0;
        let rc = unsafe {
            (self.lib.get_property)(
                self.handle,
                n.as_ptr(),
                MPV_FORMAT_INT64,
                (&mut i as *mut i64) as *mut c_void,
            )
        };
        if rc >= 0 { Some(i) } else { None }
    }

    pub fn get_property_flag(&self, name: &str) -> Option<bool> {
        let n = CString::new(name).ok()?;
        let mut f: c_int = 0;
        let rc = unsafe {
            (self.lib.get_property)(
                self.handle,
                n.as_ptr(),
                MPV_FORMAT_FLAG,
                (&mut f as *mut c_int) as *mut c_void,
            )
        };
        if rc >= 0 { Some(f != 0) } else { None }
    }

    pub fn get_property_string(&self, name: &str) -> Option<String> {
        let n = CString::new(name).ok()?;
        let ptr = unsafe { (self.lib.get_property_string)(self.handle, n.as_ptr()) };
        if ptr.is_null() {
            return None;
        }
        let s = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
        unsafe { (self.lib.free)(ptr as *mut c_void) };
        Some(s)
    }

    pub fn poll_event(&self) -> (c_int, c_int) {
        let ev = unsafe { (self.lib.wait_event)(self.handle, 0.0) };
        if ev.is_null() {
            return (MPV_EVENT_NONE, 0);
        }
        unsafe { ((*ev).event_id, (*ev).error) }
    }
}

impl Drop for MpvInstance {
    fn drop(&mut self) {
        unsafe {
            if !self.render.is_null() {
                (self.lib.render_free)(self.render);
                self.render = std::ptr::null_mut();
            }
            if !self.handle.is_null() {
                (self.lib.terminate_destroy)(self.handle);
                self.handle = std::ptr::null_mut();
            }
        }
    }
}
