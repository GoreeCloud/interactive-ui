//! WebAssembly entry points.
//!
//! The caller asks for room with `iui_input`, writes a UTF-8 JSON command
//! there, calls `iui_call`, then reads the reply from `iui_output`. Memory
//! views must be created again after every call, because memory can grow.

#![allow(unsafe_code)]

use crate::Bridge;
use std::cell::RefCell;

#[derive(Default)]
struct Shared {
    bridge: Bridge,
    input: Vec<u8>,
    output: String,
}

thread_local! {
    static SHARED: RefCell<Shared> = RefCell::default();
}

/// Reserve `len` bytes for the next command and return where to write them.
#[no_mangle]
pub extern "C" fn iui_input(len: usize) -> *mut u8 {
    SHARED.with_borrow_mut(|s| {
        s.input.clear();
        s.input.resize(len, 0);
        s.input.as_mut_ptr()
    })
}

/// Run the command written to the input and return the length of the reply.
#[no_mangle]
pub extern "C" fn iui_call() -> usize {
    SHARED.with_borrow_mut(|s| {
        let input = std::mem::take(&mut s.input);
        s.output = s.bridge.call(&input);
        s.output.len()
    })
}

/// Where the last reply starts.
#[no_mangle]
pub extern "C" fn iui_output() -> *const u8 {
    SHARED.with_borrow(|s| s.output.as_ptr())
}
