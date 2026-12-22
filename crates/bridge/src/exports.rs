//! Functions called from outside Rust: WebAssembly and native libraries.
//!
//! The caller opens a bridge, asks for room with `iui_input`, writes a UTF-8
//! JSON command there, calls `iui_call`, then reads the reply from
//! `iui_output`. The buffers belong to the calling thread, so one command must
//! be carried out from start to finish on the same thread; different threads
//! do not disturb each other.
//!
//! Data only ever moves through memory that Rust owns, which is why this
//! module exports functions by name but contains no unsafe blocks.

#![allow(unsafe_code)]

use crate::Bridge;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, MutexGuard, PoisonError};

struct Bridges {
    open: BTreeMap<u32, Bridge>,
    last: u32,
}

static BRIDGES: Mutex<Bridges> = Mutex::new(Bridges {
    open: BTreeMap::new(),
    last: 0,
});

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<String> = const { RefCell::new(String::new()) };
}

const STOPPED: &str = r#"{"error":{"code":"stopped","message":"InteractiveUI is closed or stopped after an internal error"}}"#;

fn bridges() -> MutexGuard<'static, Bridges> {
    BRIDGES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Create a bridge and return its handle, which is never 0 or used again.
#[no_mangle]
pub extern "C" fn iui_open() -> u32 {
    let mut bridges = bridges();
    // Four billion bridges would have to be opened before this saturates.
    bridges.last = bridges.last.saturating_add(1);
    let handle = bridges.last;
    bridges.open.insert(handle, Bridge::default());
    handle
}

/// Release a bridge and everything opened through it.
#[no_mangle]
pub extern "C" fn iui_close(handle: u32) {
    let closed = bridges().open.remove(&handle);
    drop(closed);
}

/// Reserve `len` bytes for the next command and return where to write them.
#[no_mangle]
pub extern "C" fn iui_input(len: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|input| {
        input.clear();
        input.resize(len, 0);
        input.as_mut_ptr()
    })
}

/// Run the command written to the input and return the length of the reply.
#[no_mangle]
pub extern "C" fn iui_call(handle: u32) -> usize {
    let command = INPUT.take();
    let mut bridges = bridges();
    let reply = bridges.open.get_mut(&handle).and_then(|bridge| {
        // A panic is a defect in this library. It must not take the host app
        // down with it, and the damaged bridge must not be used again.
        catch_unwind(AssertUnwindSafe(|| bridge.call(&command))).ok()
    });
    let reply = reply.unwrap_or_else(|| {
        bridges.open.remove(&handle);
        STOPPED.to_owned()
    });
    drop(bridges);
    let length = reply.len();
    OUTPUT.set(reply);
    length
}

/// Where the last reply starts. Valid until the next command on this thread.
#[no_mangle]
pub extern "C" fn iui_output() -> *const u8 {
    OUTPUT.with_borrow(|output| output.as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(handle: u32, command: &str) -> String {
        let _ = iui_input(command.len());
        INPUT.with_borrow_mut(|input| input.copy_from_slice(command.as_bytes()));
        let length = iui_call(handle);
        let reply = OUTPUT.with_borrow(Clone::clone);
        assert_eq!(reply.len(), length);
        reply
    }

    #[test]
    fn bridges_are_separate_and_can_be_closed() {
        let (a, b) = (iui_open(), iui_open());
        assert_ne!(a, b);
        let open = r#"{"op":"open","id":"i","revision":1}"#;
        assert!(call(a, open).contains(r#""handle":1"#));
        assert!(call(b, open).contains(r#""handle":1"#));
        assert!(call(b, open).contains(r#""handle":2"#));
        iui_close(a);
        iui_close(a);
        assert_eq!(call(a, open), STOPPED);
        assert!(call(b, open).contains(r#""handle":3"#));
        iui_close(b);
    }

    #[test]
    fn threads_do_not_share_buffers() {
        let handle = iui_open();
        let threads: Vec<_> = (0..4)
            .map(|t| {
                std::thread::spawn(move || {
                    for i in 0..200 {
                        let id = format!("thread-{t}-{i}");
                        let open = format!(r#"{{"op":"open","id":"{id}","revision":{i}}}"#);
                        assert!(call(handle, &open).contains("loading"));
                        let bad = format!(r#"{{"op":"open","id":"{id}"}}"#);
                        assert!(call(handle, &bad).contains("revision"));
                    }
                })
            })
            .collect();
        for thread in threads {
            assert!(thread.join().is_ok());
        }
        iui_close(handle);
    }
}
