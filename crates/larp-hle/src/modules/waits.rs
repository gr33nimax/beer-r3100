//! The title's `Sleep`, passed to the host with the call's place in the
//! title noted for the frame's waits (`larp_gpu::framewaits`): its
//! polls sleep where its render thread ends a frame and where one of its
//! pools has run out, and only the place tells those apart.
#![allow(non_snake_case)]

use std::hint::spin_loop;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HANDLE, WAIT_TIMEOUT};

use super::apu::workers;
use crate::{HleModule, hle_export, runtime};

const MAX_WAIT_SPIN_US: u32 = 200;

fn parse_wait_spin_us(raw: Option<&str>) -> u32 {
    raw.and_then(|s| s.trim().parse::<u32>().ok())
        .map_or(0, |v| v.min(MAX_WAIT_SPIN_US))
}

fn wait_spin_us() -> u32 {
    static SPIN_US: OnceLock<u32> = OnceLock::new();
    *SPIN_US.get_or_init(|| {
        let us = parse_wait_spin_us(std::env::var("LARP_WAIT_SPIN_US").ok().as_deref());
        if us > 0 {
            tracing::info!(spin_us = us, "opt-in title wait polling enabled (LARP_WAIT_SPIN_US)");
        }
        us
    })
}

fn wait_with_spin(timeout_ms: u32, spin_us: u32, mut wait: impl FnMut(u32) -> u32) -> u32 {
    if spin_us == 0 || timeout_ms == 0 {
        return wait(timeout_ms);
    }
    let window = Duration::from_micros(u64::from(spin_us));
    let started = Instant::now();
    loop {
        let res = wait(0);
        if res != WAIT_TIMEOUT || started.elapsed() >= window {
            if res != WAIT_TIMEOUT {
                return res;
            }
            return wait(timeout_ms);
        }
        spin_loop();
    }
}

extern "system" fn WaitForSingleObject(handle: HANDLE, timeout_ms: u32) -> u32 {
    wait_with_spin(timeout_ms, wait_spin_us(), |ms| unsafe {
        windows_sys::Win32::System::Threading::WaitForSingleObject(handle, ms)
    })
}

extern "system" fn WaitForSingleObjectEx(handle: HANDLE, timeout_ms: u32, alertable: i32) -> u32 {
    if alertable != 0 {
        return unsafe {
            windows_sys::Win32::System::Threading::WaitForSingleObjectEx(handle, timeout_ms, alertable)
        };
    }
    wait_with_spin(timeout_ms, wait_spin_us(), |ms| unsafe {
        windows_sys::Win32::System::Threading::WaitForSingleObjectEx(handle, ms, 0)
    })
}

/// `Sleep(ms)`: the return address is the place, and it is on the stack
/// only here, before any frame of ours.
#[unsafe(naked)]
extern "system" fn Sleep(_ms: u32) {
    core::arch::naked_asm!("mov rdx, [rsp]", "jmp {from}", from = sym sleep_from::<false>)
}

// Choose the entry point when registering imports. Regular Sleep calls
// have no audio bookkeeping, TLS lookups or extra timing checks.
#[unsafe(naked)]
extern "system" fn timed_Sleep(_ms: u32) {
    core::arch::naked_asm!("mov rdx, [rsp]", "jmp {from}", from = sym sleep_from::<true>)
}

/// `Sleep(ms)` called from `caller`.
extern "system" fn sleep_from<const TIMED: bool>(ms: u32, caller: usize) {
    // An offset past the image's end is a caller above the title, and
    // reads as one.
    let place = runtime::main_image()
        .and_then(|base| caller.checked_sub(base))
        .unwrap_or(0);
    // SAFETY: plain wait.
    let sleep = || unsafe { windows_sys::Win32::System::Threading::Sleep(ms) };
    larp_gpu::framewaits::title_sleep(place, ms, || {
        if TIMED {
            workers::timed_sleep(place, ms, sleep);
        } else {
            sleep();
        }
    });
}

pub(crate) fn module() -> HleModule {
    let mut export = hle_export!(Sleep);
    if workers::timing_enabled() {
        export.address = timed_Sleep as *const () as usize;
    }
    let mut exports = vec![export];
    if wait_spin_us() > 0 {
        exports.push(hle_export!(WaitForSingleObject));
        exports.push(hle_export!(WaitForSingleObjectEx));
    }
    HleModule {
        name: "waits",
        dlls: &["kernel32.dll", "kernelbase.dll", "api-ms-win-core-synch-*"],
        exports,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_wait_spin_us_clamps_to_max() {
        assert_eq!(parse_wait_spin_us(None), 0);
        assert_eq!(parse_wait_spin_us(Some("0")), 0);
        assert_eq!(parse_wait_spin_us(Some(" 50 ")), 50);
        assert_eq!(parse_wait_spin_us(Some("5000")), MAX_WAIT_SPIN_US);
        assert_eq!(parse_wait_spin_us(Some("abc")), 0);
    }

    #[test]
    fn wait_with_spin_catches_ready_before_blocking_and_respects_zero_timeout() {
        let mut calls = Vec::new();
        let res = wait_with_spin(10, 50, |ms| {
            calls.push(ms);
            if calls.len() < 3 { WAIT_TIMEOUT } else { 0 }
        });
        assert_eq!(res, 0);
        assert_eq!(calls, vec![0, 0, 0]);

        let mut zero_calls = Vec::new();
        let zero_res = wait_with_spin(0, 50, |ms| {
            zero_calls.push(ms);
            WAIT_TIMEOUT
        });
        assert_eq!(zero_res, WAIT_TIMEOUT);
        assert_eq!(zero_calls, vec![0]);
    }
}
