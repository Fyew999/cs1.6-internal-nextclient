//! Linux implementation (`i686-unknown-linux-gnu`).

pub mod elf_patch;
pub mod gl;
pub mod input;
pub mod memory;
pub mod module;

pub const PLATFORM_NAME: &str = "linux-i686";
