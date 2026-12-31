//! What the page calls. Requests go in through buffers from [`buffer`], which the call then frees.

use std::cell::RefCell;

thread_local! {
    /// The latest reply, kept until the page has read it.
    static REPLY: RefCell<String> = const { RefCell::new(String::new()) };
}

/// A new buffer for the page to fill.
#[unsafe(no_mangle)]
pub extern "C" fn buffer(length: usize) -> *mut u8 {
    Box::into_raw(vec![0_u8; length].into_boxed_slice()).cast()
}

/// Answers a request, and returns where the reply is. [`reply_length`] says how long it is.
///
/// # Safety
/// `data` has to come from [`buffer`] with the same length, and not have been used already.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn handle(data: *mut u8, length: usize) -> *const u8 {
    let bytes = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(data, length)) };
    REPLY.set(crate::handle(&String::from_utf8_lossy(&bytes)));
    REPLY.with_borrow(|reply| reply.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn reply_length() -> usize {
    REPLY.with_borrow(String::len)
}
