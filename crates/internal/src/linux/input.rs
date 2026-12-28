use crate::system::input::InputSnapshot;

/// On Linux, input is driven directly by the hooked `SDL_PollEvent` in `linux::gl`
/// via `core::sdl_input::handle_sdl_event`.
pub fn poll_input() -> InputSnapshot {
    InputSnapshot::default()
}

/// On Linux, keyboard events are forwarded from `linux::gl` via SDL polling.
#[allow(dead_code)]
pub fn poll_keyboard(_menu_open: bool) {}
