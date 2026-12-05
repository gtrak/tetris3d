//! Minimal XInput gamepad support via runtime-loaded `xinput1_4.dll`
//! (falling back to `xinput9_1_0.dll`). miniquad 0.4 exposes no gamepad API,
//! so we bind the two functions we need ourselves; no extra crates required.

use std::sync::OnceLock;

/// XInput gamepad button bits (xinput.h values).
pub const BTN_DPAD_UP: u16 = 0x0001;
pub const BTN_DPAD_DOWN: u16 = 0x0002;
pub const BTN_DPAD_LEFT: u16 = 0x0004;
pub const BTN_DPAD_RIGHT: u16 = 0x0008;
pub const BTN_START: u16 = 0x0010;
pub const BTN_BACK: u16 = 0x0020;
pub const BTN_LTHUMB: u16 = 0x0040;
pub const BTN_RTHUMB: u16 = 0x0080;
pub const BTN_LB: u16 = 0x0100;
pub const BTN_RB: u16 = 0x0200;
pub const BTN_A: u16 = 0x1000;
pub const BTN_B: u16 = 0x2000;
pub const BTN_X: u16 = 0x4000;
pub const BTN_Y: u16 = 0x8000;

pub const STICK_DEADZONE: i16 = 7000;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Gamepad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct State {
    pub packet: u32,
    pub gamepad: Gamepad,
}

type GetStateFn = unsafe extern "system" fn(u32, *mut State) -> i32;

unsafe extern "system" {
    fn LoadLibraryA(name: *const u8) -> *mut std::ffi::c_void;
    fn GetProcAddress(module: *mut std::ffi::c_void, name: *const u8) -> *mut std::ffi::c_void;
}

static GET_STATE: OnceLock<Option<GetStateFn>> = OnceLock::new();

fn load() -> Option<GetStateFn> {
    unsafe {
        for dll in ["xinput1_4.dll\0", "xinput9_1_0.dll\0"] {
            let m = LoadLibraryA(dll.as_ptr());
            if m.is_null() {
                continue;
            }
            let f = GetProcAddress(m, b"XInputGetState\0".as_ptr());
            if !f.is_null() {
                return Some(std::mem::transmute::<*mut std::ffi::c_void, GetStateFn>(f));
            }
        }
        None
    }
}

/// Current gamepad 0 state, or None when no controller is connected.
pub fn poll() -> Option<Gamepad> {
    let f = GET_STATE.get_or_init(load);
    let Some(f) = *f else { return None };
    let mut state = State::default();
    let code = unsafe { f(0, &mut state) };
    if code == 0 {
        Some(state.gamepad)
    } else {
        None
    }
}

/// Buttons that went down this frame, given the previous button mask.
pub fn pressed(now: u16, prev: u16) -> u16 {
    now & !prev
}

pub fn stick_axis(v: i16) -> f32 {
    // i16::MIN is genuine full-negative deflection; never remap it, or the
    // axis flips sign exactly at the physical limit
    let v = v as i32;
    if v.abs() < STICK_DEADZONE as i32 {
        0.0
    } else {
        (v as f32 / 32767.0).clamp(-1.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressed_detects_rising_edges() {
        let prev = BTN_A | BTN_B;
        let now = BTN_A | BTN_X;
        assert_eq!(pressed(now, prev), BTN_X);
        assert_eq!(pressed(prev, prev), 0);
    }

    #[test]
    fn stick_deadzone_applies() {
        assert_eq!(stick_axis(1000), 0.0);
        assert_eq!(stick_axis(-1000), 0.0);
        assert!(stick_axis(32767) > 0.9);
        assert!(stick_axis(-32767) < -0.9);
    }

    #[test]
    fn stick_extremes_keep_sign() {
        // full negative deflection must read -1, never flip to +1
        assert!(stick_axis(i16::MIN) < -0.99);
        assert!(stick_axis(i16::MAX) > 0.99);
        assert!(stick_axis(-30000) < -0.9);
        assert!(stick_axis(30000) > 0.9);
    }

    #[test]
    fn poll_without_controller_is_none() {
        // machine-dependent: must not panic either way
        let _ = poll();
    }
}