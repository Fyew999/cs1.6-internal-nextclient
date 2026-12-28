//! GoldSrc 32-bit `event_api_t` and `pmtrace_t` wrappers.

use std::ffi::{CString, c_char, c_int};

use crate::core::offsets::event_api as off;
use crate::sdk::engine::EngineApi;
use crate::sdk::vec::Vec3;

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct PmTrace {
    pub allsolid: i32,
    pub startsolid: i32,
    pub inopen: i32,
    pub inwater: i32,
    pub fraction: f32,
    pub endpos: Vec3,
    pub plane_normal: Vec3,
    pub plane_dist: f32,
    pub ent: i32,
    pub deltavelocity: Vec3,
    pub hitgroup: i32,
}

type FindModelIndexFn = unsafe extern "C" fn(path: *const c_char) -> c_int;
type LocalPlayerViewheightFn = unsafe extern "C" fn(view_ofs: *mut f32);
type SetTraceHullFn = unsafe extern "C" fn(hull: c_int);
type PlayerTraceFn = unsafe extern "C" fn(
    start: *const f32,
    end: *const f32,
    flags: i32,
    ignore_pe: i32,
    out: *mut PmTrace,
);

#[derive(Clone, Copy)]
pub struct EventApi {
    base: usize,
}

impl EventApi {
    pub fn from_engine(api: EngineApi) -> Option<Self> {
        api.event_api().and_then(Self::from_addr)
    }

    pub fn from_addr(base: usize) -> Option<Self> {
        (base != 0).then_some(Self { base })
    }

    #[inline]
    unsafe fn slot_addr(&self, offset: usize) -> usize {
        unsafe { ((self.base + offset) as *const usize).read() }
    }

    pub fn find_model_index(&self, path: &str) -> i32 {
        let addr = unsafe { self.slot_addr(off::FIND_MODEL_INDEX) };
        if addr == 0 {
            return 0;
        }
        let Ok(cpath) = CString::new(path) else {
            return 0;
        };
        let f: FindModelIndexFn = unsafe { std::mem::transmute(addr) };
        unsafe { f(cpath.as_ptr()) }
    }

    pub fn set_trace_hull(&self, hull: i32) {
        let addr = unsafe { self.slot_addr(off::SET_TRACE_HULL) };
        if addr == 0 {
            return;
        }
        let f: SetTraceHullFn = unsafe { std::mem::transmute(addr) };
        unsafe { f(hull) };
    }

    pub fn local_player_viewheight(&self) -> Option<Vec3> {
        let addr = unsafe { self.slot_addr(off::LOCAL_PLAYER_VIEWHEIGHT) };
        if addr == 0 {
            return None;
        }
        let f: LocalPlayerViewheightFn = unsafe { std::mem::transmute(addr) };
        let mut out = [0.0f32; 3];
        unsafe { f(out.as_mut_ptr()) };
        Some(Vec3::new(out[0], out[1], out[2]))
    }

    pub fn player_trace(
        &self,
        start: Vec3,
        end: Vec3,
        flags: i32,
        ignore_pe: i32,
    ) -> Option<PmTrace> {
        let addr = unsafe { self.slot_addr(off::PLAYER_TRACE) };
        if addr == 0 {
            return None;
        }
        let f: PlayerTraceFn = unsafe { std::mem::transmute(addr) };
        let start_arr = [start.x, start.y, start.z];
        let end_arr = [end.x, end.y, end.z];
        let mut out = PmTrace::default();
        unsafe {
            f(
                start_arr.as_ptr(),
                end_arr.as_ptr(),
                flags,
                ignore_pe,
                &mut out,
            )
        };
        Some(out)
    }
}
