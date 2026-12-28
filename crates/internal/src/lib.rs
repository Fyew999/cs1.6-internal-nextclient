pub mod config;
pub mod core;
pub mod features;
pub mod hooks;
#[cfg(target_os = "linux")]
mod linux;
pub mod sdk;
mod system;
mod ui;
#[cfg(target_os = "windows")]
mod windows;

pub(crate) fn render_overlay_frame(width: f32, height: f32, dt: f32) {
    core::runtime::render_frame(width, height, dt);
}

#[unsafe(no_mangle)]
pub extern "C" fn simona_cs16_version() -> u32 {
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn simona_cs16_platform() -> *const std::ffi::c_char {
    // Returned strings are static and null-terminated.
    match system::platform::platform_name() {
        "linux-i686" => c"linux-i686".as_ptr(),
        "windows-i686" => c"windows-i686".as_ptr(),
        _ => c"unknown".as_ptr(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn simona_cs16_init() -> bool {
    core::runtime::init()
}

#[unsafe(no_mangle)]
pub extern "C" fn simona_cs16_render_frame(width: f32, height: f32, dt: f32) {
    core::runtime::render_frame(width, height, dt);
}

#[unsafe(no_mangle)]
pub extern "C" fn simona_cs16_toggle_menu() {
    core::runtime::toggle_menu();
}

#[unsafe(no_mangle)]
pub extern "C" fn simona_cs16_set_mouse_pos(x: f32, y: f32) {
    core::runtime::set_mouse_pos(x, y);
}

#[unsafe(no_mangle)]
pub extern "C" fn simona_cs16_set_mouse_button(button: u32, down: bool) {
    core::runtime::set_mouse_button(button as usize, down);
}

#[unsafe(no_mangle)]
pub extern "C" fn simona_cs16_set_key(key: imgui::Key, down: bool) {
    core::runtime::set_key(key, down);
}

#[unsafe(no_mangle)]
pub extern "C" fn simona_cs16_is_menu_open() -> bool {
    core::runtime::is_menu_open()
}

#[unsafe(no_mangle)]
pub extern "C" fn simona_cs16_shutdown() {
    core::runtime::shutdown();
}
