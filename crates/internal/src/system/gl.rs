//! Cross-platform OpenGL fixed-function state helpers for flat chams (with alpha) and world fog.

use std::cell::RefCell;
use std::time::Instant;

thread_local! {
    static LAST_FRAME: RefCell<Option<Instant>> = const { RefCell::new(None) };
}

/// Returns elapsed seconds since the previous frame on this thread (defaults to 1/60s).
pub fn next_frame_dt() -> f32 {
    LAST_FRAME.with(|cell| {
        let now = Instant::now();
        let dt = cell
            .borrow()
            .map(|prev| now.duration_since(prev).as_secs_f32())
            .unwrap_or(1.0 / 60.0);
        *cell.borrow_mut() = Some(now);
        dt
    })
}

const GL_DEPTH_TEST: u32 = 0x0B71;
const GL_CULL_FACE: u32 = 0x0B44;
const GL_BLEND: u32 = 0x0BE2;
const GL_ONE: u32 = 1;
const GL_SRC_ALPHA: u32 = 0x0302;
const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_LINES: u32 = 0x0001;
const GL_LINE_STRIP: u32 = 0x0003;
const GL_QUADS: u32 = 0x0007;
const GL_QUAD_STRIP: u32 = 0x0008;
const GL_SMOOTH: u32 = 0x1D01;
const GL_ENABLE_BIT: u32 = 0x0000_2000;
const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;
const GL_DEPTH_BUFFER_BIT: u32 = 0x0000_0100;
const GL_LINE_BIT: u32 = 0x0000_0004;
const GL_LIGHTING_BIT: u32 = 0x0000_0040;
const GL_LESS: u32 = 0x0201;
const GL_GREATER: u32 = 0x0204;
const GL_DEPTH_FUNC: u32 = 0x0B74;
const GL_TEXTURE_ENV: u32 = 0x2300;
const GL_TEXTURE_ENV_MODE: u32 = 0x2200;
const GL_TEXTURE_ENV_COLOR: u32 = 0x2201;
const GL_REPLACE: i32 = 0x1E01;
const GL_COMBINE: i32 = 0x8570;
const GL_COMBINE_RGB: u32 = 0x8571;
const GL_COMBINE_ALPHA: u32 = 0x8572;
const GL_SOURCE0_RGB: u32 = 0x8580;
const GL_SOURCE0_ALPHA: u32 = 0x8588;
const GL_CONSTANT: i32 = 0x8576;
const GL_FOG: u32 = 0x0B60;
const GL_FOG_MODE: u32 = 0x0B65;
const GL_FOG_START: u32 = 0x0B63;
const GL_FOG_END: u32 = 0x0B64;
const GL_FOG_COLOR: u32 = 0x0B66;
const GL_LINEAR: i32 = 0x2601;

/// OpenGL state captured before a chams pass and restored afterwards.
#[derive(Debug, Clone, Copy)]
pub struct GlState {
    texture_enabled: bool,
    depth_enabled: bool,
    blend_enabled: bool,
    depth_func: i32,
    tex_env_mode: i32,
    combine_rgb: i32,
    combine_alpha: i32,
    source0_rgb: i32,
    source0_alpha: i32,
    tex_env_color: [f32; 4],
}

impl GlState {
    /// Snapshots texture-env, blend, and depth state of the current GL context.
    pub fn capture() -> Self {
        let mut depth_func = 0;
        let mut tex_env_mode = 0;
        let mut combine_rgb = 0;
        let mut combine_alpha = 0;
        let mut source0_rgb = 0;
        let mut source0_alpha = 0;
        let mut tex_env_color = [0.0f32; 4];
        let (texture_enabled, depth_enabled, blend_enabled) = unsafe {
            gl_get_integerv(GL_DEPTH_FUNC, &mut depth_func);
            gl_get_tex_enviv(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, &mut tex_env_mode);
            gl_get_tex_enviv(GL_TEXTURE_ENV, GL_COMBINE_RGB, &mut combine_rgb);
            gl_get_tex_enviv(GL_TEXTURE_ENV, GL_COMBINE_ALPHA, &mut combine_alpha);
            gl_get_tex_enviv(GL_TEXTURE_ENV, GL_SOURCE0_RGB, &mut source0_rgb);
            gl_get_tex_enviv(GL_TEXTURE_ENV, GL_SOURCE0_ALPHA, &mut source0_alpha);
            gl_get_tex_envfv(
                GL_TEXTURE_ENV,
                GL_TEXTURE_ENV_COLOR,
                tex_env_color.as_mut_ptr(),
            );
            (
                gl_is_enabled(GL_TEXTURE_2D) != 0,
                gl_is_enabled(GL_DEPTH_TEST) != 0,
                gl_is_enabled(GL_BLEND) != 0,
            )
        };
        Self {
            texture_enabled,
            depth_enabled,
            blend_enabled,
            depth_func,
            tex_env_mode,
            combine_rgb,
            combine_alpha,
            source0_rgb,
            source0_alpha,
            tex_env_color,
        }
    }

    /// Restores the captured GL state.
    pub fn restore(self) {
        unsafe {
            gl_tex_envi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, self.tex_env_mode);
            gl_tex_envi(GL_TEXTURE_ENV, GL_COMBINE_RGB, self.combine_rgb);
            gl_tex_envi(GL_TEXTURE_ENV, GL_COMBINE_ALPHA, self.combine_alpha);
            gl_tex_envi(GL_TEXTURE_ENV, GL_SOURCE0_RGB, self.source0_rgb);
            gl_tex_envi(GL_TEXTURE_ENV, GL_SOURCE0_ALPHA, self.source0_alpha);
            gl_tex_envfv(
                GL_TEXTURE_ENV,
                GL_TEXTURE_ENV_COLOR,
                self.tex_env_color.as_ptr(),
            );
            if self.texture_enabled {
                gl_enable(GL_TEXTURE_2D);
            } else {
                gl_disable(GL_TEXTURE_2D);
            }
            if self.blend_enabled {
                gl_enable(GL_BLEND);
            } else {
                gl_disable(GL_BLEND);
            }
            gl_depth_func(self.depth_func as u32);
            if self.depth_enabled {
                gl_enable(GL_DEPTH_TEST);
            } else {
                gl_disable(GL_DEPTH_TEST);
            }
        }
    }
}

fn apply_constant_rgba(rgba: [f32; 4]) {
    unsafe {
        gl_enable(GL_TEXTURE_2D);
        gl_tex_envi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_COMBINE);
        gl_tex_envi(GL_TEXTURE_ENV, GL_COMBINE_RGB, GL_REPLACE);
        gl_tex_envi(GL_TEXTURE_ENV, GL_SOURCE0_RGB, GL_CONSTANT);
        gl_tex_envi(GL_TEXTURE_ENV, GL_COMBINE_ALPHA, GL_REPLACE);
        gl_tex_envi(GL_TEXTURE_ENV, GL_SOURCE0_ALPHA, GL_CONSTANT);
        gl_tex_envfv(GL_TEXTURE_ENV, GL_TEXTURE_ENV_COLOR, rgba.as_ptr());
        if rgba[3] < 0.995 {
            gl_enable(GL_BLEND);
            gl_blend_func(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
        } else {
            gl_disable(GL_BLEND);
        }
    }
}

/// Sets the through-wall pass: flat constant RGBA with depth testing disabled.
pub fn begin_through_wall_pass(color: [f32; 4]) {
    apply_constant_rgba(color);
    unsafe {
        gl_depth_func(GL_GREATER);
        gl_disable(GL_DEPTH_TEST);
    }
}

/// Sets the visible pass: flat constant RGBA with depth testing enabled (`GL_LESS`).
pub fn begin_visible_pass(color: [f32; 4]) {
    apply_constant_rgba(color);
    unsafe {
        gl_enable(GL_DEPTH_TEST);
        gl_depth_func(GL_LESS);
    }
}

/// Applies or disables OpenGL 1.1 linear world fog for the upcoming 3D scene frame.
pub fn apply_world_fog(enabled: bool, color: [f32; 4], start: f32, end: f32) {
    unsafe {
        if !enabled {
            gl_disable(GL_FOG);
            return;
        }
        let fog_end = end.max(start + 10.0);
        gl_enable(GL_FOG);
        gl_fogi(GL_FOG_MODE, GL_LINEAR);
        gl_fogfv(GL_FOG_COLOR, color.as_ptr());
        gl_fogf(GL_FOG_START, start.max(0.0));
        gl_fogf(GL_FOG_END, fog_end);
    }
}

/// Begins a 3D additive-glow OpenGL pass inside `HUD_DrawTransparentTriangles`.
/// Depth-tested against world geometry, depth writes disabled, smooth vertex color gradients.
pub fn begin_additive_3d() {
    unsafe {
        gl_push_attrib(
            GL_ENABLE_BIT | GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | GL_LINE_BIT | GL_LIGHTING_BIT,
        );
        gl_disable(GL_TEXTURE_2D);
        gl_disable(GL_CULL_FACE);
        gl_enable(GL_DEPTH_TEST);
        gl_depth_mask(0);
        gl_enable(GL_BLEND);
        gl_blend_func(GL_SRC_ALPHA, GL_ONE);
        gl_shade_model(GL_SMOOTH);
    }
}

/// Restores OpenGL state captured by [`begin_additive_3d`].
pub fn end_additive_3d() {
    unsafe {
        gl_depth_mask(1);
        gl_pop_attrib();
    }
}

/// One vertical slice of a 3D gradient ribbon (`GL_QUAD_STRIP`).
#[derive(Clone, Copy)]
pub struct RibbonSlice {
    pub bot: [f32; 3],
    pub top: [f32; 3],
    pub bot_col: [f32; 4],
    pub top_col: [f32; 4],
}

/// Draws a 3D vertical gradient quad strip.
pub fn draw_3d_quad_strip(verts: &[RibbonSlice]) {
    if verts.len() < 2 {
        return;
    }
    unsafe {
        gl_begin(GL_QUAD_STRIP);
        for v in verts {
            gl_color4f(v.bot_col[0], v.bot_col[1], v.bot_col[2], v.bot_col[3]);
            gl_vertex3f(v.bot[0], v.bot[1], v.bot[2]);
            gl_color4f(v.top_col[0], v.top_col[1], v.top_col[2], v.top_col[3]);
            gl_vertex3f(v.top[0], v.top[1], v.top[2]);
        }
        gl_end();
    }
}

/// Draws a 3D line strip with per-vertex RGBA colors.
pub fn draw_3d_line_strip(verts: &[([f32; 3], [f32; 4])], width: f32) {
    if verts.len() < 2 {
        return;
    }
    unsafe {
        gl_line_width(width.clamp(1.0, 10.0));
        gl_begin(GL_LINE_STRIP);
        for &(p, c) in verts {
            gl_color4f(c[0], c[1], c[2], c[3]);
            gl_vertex3f(p[0], p[1], p[2]);
        }
        gl_end();
    }
}

/// Draws a single 3D quad with per-vertex RGBA colors (for soft-edged additive beams).
pub fn draw_3d_quad(verts: [([f32; 3], [f32; 4]); 4]) {
    unsafe {
        gl_begin(GL_QUADS);
        for (p, c) in verts {
            gl_color4f(c[0], c[1], c[2], c[3]);
            gl_vertex3f(p[0], p[1], p[2]);
        }
        gl_end();
    }
}

/// Draws a batch of independent 3D line segments (`(a, b, rgba)`).
pub fn draw_3d_lines(segs: &[([f32; 3], [f32; 3], [f32; 4])], width: f32) {
    if segs.is_empty() {
        return;
    }
    unsafe {
        gl_line_width(width.clamp(1.0, 10.0));
        gl_begin(GL_LINES);
        for &(a, b, c) in segs {
            gl_color4f(c[0], c[1], c[2], c[3]);
            gl_vertex3f(a[0], a[1], a[2]);
            gl_vertex3f(b[0], b[1], b[2]);
        }
        gl_end();
    }
}

macro_rules! declare_gl_imports {
    ($(
        #[$meta:meta]
        fn $name:ident($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)?;
    )*) => {
        #[cfg(target_os = "linux")]
        unsafe extern "C" {
            $(
                #[$meta]
                fn $name($($arg: $ty),*) $(-> $ret)?;
            )*
        }

        #[cfg(target_os = "windows")]
        #[link(name = "opengl32")]
        unsafe extern "system" {
            $(
                #[$meta]
                fn $name($($arg: $ty),*) $(-> $ret)?;
            )*
        }
    };
}

declare_gl_imports! {
    #[link_name = "glEnable"]
    fn gl_enable(cap: u32);
    #[link_name = "glDisable"]
    fn gl_disable(cap: u32);
    #[link_name = "glBlendFunc"]
    fn gl_blend_func(sfactor: u32, dfactor: u32);
    #[link_name = "glDepthFunc"]
    fn gl_depth_func(func: u32);
    #[link_name = "glIsEnabled"]
    fn gl_is_enabled(cap: u32) -> u8;
    #[link_name = "glGetIntegerv"]
    fn gl_get_integerv(pname: u32, data: *mut i32);
    #[link_name = "glTexEnvi"]
    fn gl_tex_envi(target: u32, pname: u32, param: i32);
    #[link_name = "glTexEnvfv"]
    fn gl_tex_envfv(target: u32, pname: u32, params: *const f32);
    #[link_name = "glGetTexEnviv"]
    fn gl_get_tex_enviv(target: u32, pname: u32, params: *mut i32);
    #[link_name = "glGetTexEnvfv"]
    fn gl_get_tex_envfv(target: u32, pname: u32, params: *mut f32);
    #[link_name = "glFogi"]
    fn gl_fogi(pname: u32, param: i32);
    #[link_name = "glFogf"]
    fn gl_fogf(pname: u32, param: f32);
    #[link_name = "glFogfv"]
    fn gl_fogfv(pname: u32, params: *const f32);
    #[link_name = "glPushAttrib"]
    fn gl_push_attrib(mask: u32);
    #[link_name = "glPopAttrib"]
    fn gl_pop_attrib();
    #[link_name = "glDepthMask"]
    fn gl_depth_mask(flag: u8);
    #[link_name = "glShadeModel"]
    fn gl_shade_model(mode: u32);
    #[link_name = "glLineWidth"]
    fn gl_line_width(width: f32);
    #[link_name = "glBegin"]
    fn gl_begin(mode: u32);
    #[link_name = "glEnd"]
    fn gl_end();
    #[link_name = "glColor4f"]
    fn gl_color4f(r: f32, g: f32, b: f32, a: f32);
    #[link_name = "glVertex3f"]
    fn gl_vertex3f(x: f32, y: f32, z: f32);
}
