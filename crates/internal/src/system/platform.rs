//! OS-agnostic platform facade over `linux/` and `windows/` low-level backends.

#[cfg(target_os = "linux")]
use crate::linux as os;
#[cfg(target_os = "windows")]
use crate::windows as os;

pub fn platform_name() -> &'static str {
    os::PLATFORM_NAME
}

pub fn install_hooks() -> bool {
    os::gl::install_hooks()
}

pub fn uninstall_hooks() {
    os::gl::uninstall_hooks()
}

#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn find_module_base(module_name: &str) -> Option<usize> {
    os::module::find_module_base(module_name)
}

pub fn find_export(module_name: &str, symbol: &str) -> Option<usize> {
    os::module::find_export(module_name, symbol)
}

pub fn module_bytes(module_name: &str) -> Option<(usize, &'static [u8])> {
    os::module::module_bytes(module_name)
}

/// Returns the per-user configuration directory (`~/.simona/cs-1-6` or
/// `%USERPROFILE%\.simona\cs-1-6`).
pub fn configs_dir() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "windows")]
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .or_else(|| std::env::var_os("APPDATA"));
    #[cfg(not(target_os = "windows"))]
    let home = std::env::var_os("HOME");

    home.map(|h| std::path::PathBuf::from(h).join(".simona").join("cs-1-6"))
}
