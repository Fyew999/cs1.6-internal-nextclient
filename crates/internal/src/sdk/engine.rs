//! GoldSrc `cl_enginefunc_t` and `triangleapi_t` 32-bit ABI wrappers.

use std::ffi::{CStr, CString, c_char, c_int};

use crate::core::offsets::{efx_api as efx_off, engine as off};
use crate::sdk::vec::Vec3;

type GetMaxClientsFn = unsafe extern "C" fn() -> c_int;
type GetLocalPlayerFn = unsafe extern "C" fn() -> *const u8;
type GetEntityByIndexFn = unsafe extern "C" fn(idx: c_int) -> *const u8;
type GetPlayerInfoFn = unsafe extern "C" fn(ent_num: c_int, pinfo: *mut HudPlayerInfo);
type WorldToScreenFn = unsafe extern "C" fn(world: *const f32, screen: *mut f32) -> c_int;
type GetClientTimeFn = unsafe extern "C" fn() -> f32;
type GetCvarFloatFn = unsafe extern "C" fn(name: *const c_char) -> f32;
type GetViewAnglesFn = unsafe extern "C" fn(angles: *mut f32);
type SetViewAnglesFn = unsafe extern "C" fn(angles: *const f32);
type GetServerGravityFn = unsafe extern "C" fn() -> f32;
type SetFilterModeFn = unsafe extern "C" fn(mode: c_int);
type SetFilterColorFn = unsafe extern "C" fn(r: f32, g: f32, b: f32);
type SetFilterBrightnessFn = unsafe extern "C" fn(brightness: f32);
type CvarSetFn = unsafe extern "C" fn(name: *const c_char, value: *const c_char);
type RBeamPointsFn = unsafe extern "C" fn(
    start: *mut f32,
    end: *mut f32,
    model_index: c_int,
    life: f32,
    width: f32,
    amplitude: f32,
    brightness: f32,
    speed: f32,
    start_frame: c_int,
    framerate: f32,
    r: f32,
    g: f32,
    b: f32,
) -> *mut u8;

pub const MIN_USER_PTR: usize = 0x10000;

#[inline]
pub fn is_plausible_entity_ptr(ptr: *const u8) -> bool {
    let addr = ptr as usize;
    // Before the map/client state is initialised GoldSrc computes
    // `cl_entities + index * sizeof(cl_entity)` from a null `cl_entities`
    // (e.g. `0xbb8` for local player 0), so null checks alone are not enough.
    (MIN_USER_PTR..=usize::MAX - 0x1000).contains(&addr)
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HudPlayerInfo {
    pub name: *const c_char,
    pub ping: i16,
    pub thisplayer: u8,
    pub spectator: u8,
    pub packetloss: u8,
    pub model: *const c_char,
    pub topcolor: i16,
    pub bottomcolor: i16,
    pub m_n_steam_id: [u32; 2],
}

impl Default for HudPlayerInfo {
    fn default() -> Self {
        Self {
            name: std::ptr::null(),
            ping: 0,
            thisplayer: 0,
            spectator: 0,
            packetloss: 0,
            model: std::ptr::null(),
            topcolor: 0,
            bottomcolor: 0,
            m_n_steam_id: [0; 2],
        }
    }
}

/// Thin wrapper over GoldSrc's `gEngfuncs` (`cl_enginefunc_t`) table.
#[derive(Clone, Copy)]
pub struct EngineApi {
    base: usize,
}

impl EngineApi {
    pub fn from_addr(base: usize) -> Option<Self> {
        (base != 0).then_some(Self { base })
    }

    #[inline]
    unsafe fn slot_addr(&self, offset: usize) -> usize {
        unsafe { ((self.base + offset) as *const usize).read() }
    }

    pub fn max_clients(&self) -> i32 {
        let addr = unsafe { self.slot_addr(off::GET_MAX_CLIENTS) };
        if addr == 0 {
            return 0;
        }
        let f: GetMaxClientsFn = unsafe { std::mem::transmute(addr) };
        unsafe { f() }.clamp(0, 64)
    }

    pub fn local_player(&self) -> Option<*const u8> {
        let addr = unsafe { self.slot_addr(off::GET_LOCAL_PLAYER) };
        if addr == 0 {
            return None;
        }
        let f: GetLocalPlayerFn = unsafe { std::mem::transmute(addr) };
        let ptr = unsafe { f() };
        is_plausible_entity_ptr(ptr).then_some(ptr)
    }

    pub fn view_model(&self) -> Option<*const u8> {
        let addr = unsafe { self.slot_addr(off::GET_VIEW_MODEL) };
        if addr == 0 {
            return None;
        }
        let f: GetLocalPlayerFn = unsafe { std::mem::transmute(addr) };
        let ptr = unsafe { f() };
        is_plausible_entity_ptr(ptr).then_some(ptr)
    }

    pub fn entity_by_index(&self, idx: i32) -> Option<*const u8> {
        let addr = unsafe { self.slot_addr(off::GET_ENTITY_BY_INDEX) };
        if addr == 0 {
            return None;
        }
        let f: GetEntityByIndexFn = unsafe { std::mem::transmute(addr) };
        let ptr = unsafe { f(idx) };
        is_plausible_entity_ptr(ptr).then_some(ptr)
    }

    /// Resolves a model table index (e.g. `entity_state_s::weaponmodel`) to its model name string.
    pub fn model_name_by_index(&self, index: i32) -> Option<String> {
        if index <= 0 {
            return None;
        }
        let addr = unsafe { self.slot_addr(off::GET_MODEL_BY_INDEX) };
        if addr == 0 {
            return None;
        }
        let f: GetEntityByIndexFn = unsafe { std::mem::transmute(addr) };
        let model_ptr = unsafe { f(index) };
        if model_ptr.is_null() {
            return None;
        }
        let bytes = unsafe {
            std::slice::from_raw_parts(model_ptr, crate::core::offsets::model::NAME_MAX)
        };
        let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        std::str::from_utf8(&bytes[..len]).ok().map(str::to_owned)
    }

    pub fn player_name(&self, idx: i32) -> Option<String> {
        let addr = unsafe { self.slot_addr(off::GET_PLAYER_INFO) };
        if addr == 0 {
            return None;
        }
        let f: GetPlayerInfoFn = unsafe { std::mem::transmute(addr) };
        let mut info = HudPlayerInfo::default();
        unsafe { f(idx, &mut info) };
        if info.name.is_null() {
            return None;
        }
        unsafe { CStr::from_ptr(info.name) }
            .to_str()
            .ok()
            .map(|s| s.to_owned())
    }

    pub fn is_player_spectator(&self, idx: i32) -> bool {
        let addr = unsafe { self.slot_addr(off::GET_PLAYER_INFO) };
        if addr == 0 {
            return false;
        }
        let f: GetPlayerInfoFn = unsafe { std::mem::transmute(addr) };
        let mut info = HudPlayerInfo::default();
        unsafe { f(idx, &mut info) };
        info.spectator != 0
    }

    pub fn get_view_angles(&self) -> Option<Vec3> {
        let addr = unsafe { self.slot_addr(off::GET_VIEW_ANGLES) };
        if addr == 0 {
            return None;
        }
        let f: GetViewAnglesFn = unsafe { std::mem::transmute(addr) };
        let mut out = [0.0f32; 3];
        unsafe { f(out.as_mut_ptr()) };
        Some(Vec3::new(out[0], out[1], out[2]))
    }

    pub fn set_view_angles(&self, angles: Vec3) {
        let addr = unsafe { self.slot_addr(off::SET_VIEW_ANGLES) };
        if addr == 0 {
            return;
        }
        let f: SetViewAnglesFn = unsafe { std::mem::transmute(addr) };
        let values = [angles.x, angles.y, angles.z];
        unsafe { f(values.as_ptr()) };
    }

    pub fn server_gravity(&self) -> Option<f32> {
        let addr = unsafe { self.slot_addr(off::GET_SERVER_GRAVITY) };
        if addr == 0 {
            return None;
        }
        let f: GetServerGravityFn = unsafe { std::mem::transmute(addr) };
        let g = unsafe { f() };
        (g.is_finite() && g > 0.0).then_some(g)
    }

    pub fn set_filter_mode(&self, mode: i32) {
        let addr = unsafe { self.slot_addr(off::SET_FILTER_MODE) };
        if addr == 0 {
            return;
        }
        let f: SetFilterModeFn = unsafe { std::mem::transmute(addr) };
        unsafe { f(mode) };
    }

    pub fn set_filter_color(&self, r: f32, g: f32, b: f32) {
        let addr = unsafe { self.slot_addr(off::SET_FILTER_COLOR) };
        if addr == 0 {
            return;
        }
        let f: SetFilterColorFn = unsafe { std::mem::transmute(addr) };
        unsafe { f(r, g, b) };
    }

    pub fn set_filter_brightness(&self, brightness: f32) {
        let addr = unsafe { self.slot_addr(off::SET_FILTER_BRIGHTNESS) };
        if addr == 0 {
            return;
        }
        let f: SetFilterBrightnessFn = unsafe { std::mem::transmute(addr) };
        unsafe { f(brightness) };
    }

    pub fn cvar_set(&self, name: &str, value: &str) {
        let addr = unsafe { self.slot_addr(off::CVAR_SET) };
        if addr == 0 {
            return;
        }
        let (Ok(cname), Ok(cval)) = (CString::new(name), CString::new(value)) else {
            return;
        };
        let f: CvarSetFn = unsafe { std::mem::transmute(addr) };
        unsafe { f(cname.as_ptr(), cval.as_ptr()) };
    }

    /// Spawns a native 3D GoldSrc world beam via `pEfxAPI->R_BeamPoints`.
    #[allow(clippy::too_many_arguments)]
    pub fn beam_points(
        &self,
        start: Vec3,
        end: Vec3,
        model_index: i32,
        life: f32,
        width: f32,
        rgba: [f32; 4],
    ) {
        if model_index <= 0 {
            return;
        }
        let Some(efx) = self.efx_api() else {
            return;
        };
        let addr = unsafe { ((efx + efx_off::R_BEAM_POINTS) as *const usize).read() };
        if addr == 0 {
            return;
        }
        let f: RBeamPointsFn = unsafe { std::mem::transmute(addr) };
        let mut s = [start.x, start.y, start.z];
        let mut e = [end.x, end.y, end.z];
        unsafe {
            f(
                s.as_mut_ptr(),
                e.as_mut_ptr(),
                model_index,
                life,
                width,
                0.0,
                rgba[3].clamp(0.05, 1.0),
                2.0,
                0,
                0.0,
                rgba[0],
                rgba[1],
                rgba[2],
            );
        }
    }

    pub fn event_api(&self) -> Option<usize> {
        let addr = unsafe { self.slot_addr(off::EVENT_API) };
        (addr != 0).then_some(addr)
    }

    pub fn efx_api(&self) -> Option<usize> {
        let addr = unsafe { self.slot_addr(off::PEFX_API) };
        (addr != 0).then_some(addr)
    }

    pub fn client_time(&self) -> Option<f32> {
        let addr = unsafe { self.slot_addr(off::GET_CLIENT_TIME) };
        if addr == 0 {
            return None;
        }
        let f: GetClientTimeFn = unsafe { std::mem::transmute(addr) };
        Some(unsafe { f() })
    }

    /// Clears the engine HUD crosshair sprite (e.g. sniper scope crosshair) via `pfnSetCrosshair`.
    pub fn clear_crosshair(&self) {
        let addr = unsafe { self.slot_addr(off::SET_CROSSHAIR) };
        if addr == 0 {
            return;
        }
        let f: unsafe extern "C" fn(i32, i32, i32, i32, i32, i32, i32, i32) =
            unsafe { std::mem::transmute(addr) };
        unsafe { f(0, 0, 0, 0, 0, 0, 0, 0) };
    }

    pub fn cvar_float(&self, name: &str) -> Option<f32> {
        let addr = unsafe { self.slot_addr(off::GET_CVAR_FLOAT) };
        if addr == 0 {
            return None;
        }
        let cstr = CString::new(name).ok()?;
        let f: GetCvarFloatFn = unsafe { std::mem::transmute(addr) };
        let val = unsafe { f(cstr.as_ptr()) };
        val.is_finite().then_some(val)
    }

    /// Reads the active connection's round-trip latency in seconds from `pNetAPI->Status`.
    pub fn net_latency(&self) -> Option<f64> {
        let net_api = unsafe { self.slot_addr(off::PNET_API) };
        if net_api == 0 {
            return None;
        }
        let status_fn = unsafe {
            ((net_api + crate::core::offsets::net_api::STATUS) as *const usize).read_unaligned()
        };
        if status_fn == 0 {
            return None;
        }
        let mut buf = [0u8; crate::core::offsets::net_api::STATUS_SIZE];
        let f: unsafe extern "C" fn(*mut u8) = unsafe { std::mem::transmute(status_fn) };
        unsafe { f(buf.as_mut_ptr()) };
        let connected = i32::from_le_bytes([
            buf[crate::core::offsets::net_api::STATUS_CONNECTED],
            buf[crate::core::offsets::net_api::STATUS_CONNECTED + 1],
            buf[crate::core::offsets::net_api::STATUS_CONNECTED + 2],
            buf[crate::core::offsets::net_api::STATUS_CONNECTED + 3],
        ]);
        if connected == 0 {
            return None;
        }
        let lat_off = crate::core::offsets::net_api::STATUS_LATENCY;
        let latency = f64::from_le_bytes([
            buf[lat_off],
            buf[lat_off + 1],
            buf[lat_off + 2],
            buf[lat_off + 3],
            buf[lat_off + 4],
            buf[lat_off + 5],
            buf[lat_off + 6],
            buf[lat_off + 7],
        ]);
        latency.is_finite().then(|| latency.clamp(0.0, 1.5))
    }

    /// Projects a 3D world point to 2D screen pixels using `pTriAPI->WorldToScreen`.
    /// Returns `None` if the point is behind the camera.
    pub fn world_to_screen(&self, world: Vec3, screen_w: f32, screen_h: f32) -> Option<[f32; 2]> {
        let tri_api = unsafe { self.slot_addr(off::PTRI_API) };
        if tri_api == 0 {
            return None;
        }
        let w2s_addr = unsafe { ((tri_api + off::TRI_WORLD_TO_SCREEN) as *const usize).read() };
        if w2s_addr == 0 {
            return None;
        }
        let w2s: WorldToScreenFn = unsafe { std::mem::transmute(w2s_addr) };
        let w = [world.x, world.y, world.z];
        let mut s = [0.0f32; 3];
        let behind = unsafe { w2s(w.as_ptr(), s.as_mut_ptr()) };
        if behind != 0 {
            return None;
        }
        let x = (1.0 + s[0]) * 0.5 * screen_w;
        let y = (1.0 - s[1]) * 0.5 * screen_h;
        Some([x, y])
    }
}
