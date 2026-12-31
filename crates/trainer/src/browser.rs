//! What the page calls. Data goes in through buffers from [`buffer`], which the call then frees.

use std::cell::RefCell;

use gf_strategies::dice_game::Saved;

use super::{Coach, table_rules};

thread_local! {
    static COACH: RefCell<Option<Coach>> = const { RefCell::new(None) };
    /// The latest reply, kept until the page has read it.
    static REPLY: RefCell<String> = const { RefCell::new(String::new()) };
}

/// A new buffer for the page to fill.
#[unsafe(no_mangle)]
pub extern "C" fn buffer(length: usize) -> *mut u8 {
    Box::into_raw(vec![0_u8; length].into_boxed_slice()).cast()
}

/// # Safety
/// `data` has to come from [`buffer`] with the same length, and not have been used already.
unsafe fn take(data: *mut u8, length: usize) -> Box<[u8]> {
    unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(data, length)) }
}

/// Starts the coach from the saved values of starting a turn. Says whether they fit.
///
/// # Safety
/// As for [`take`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn start(data: *mut u8, length: usize) -> bool {
    let bytes = unsafe { take(data, length) };
    let (values, _) = bytes.as_chunks();
    let starts = values.iter().map(|b| f32::from_le_bytes(*b)).collect();
    let saved = Saved::new(table_rules(), starts);
    let fits = saved.is_ok();
    COACH.set(saved.ok().map(Coach::new));
    fits
}

/// Adds the saved steals for a player on `score`. Says whether they fit.
///
/// # Safety
/// As for [`take`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn add_steals(score: u32, data: *mut u8, length: usize) -> bool {
    let bytes = unsafe { take(data, length) };
    let (values, _) = bytes.as_chunks();
    let steals = values.iter().map(|b| u16::from_le_bytes(*b)).collect();
    COACH.with_borrow_mut(|coach| {
        coach
            .as_mut()
            .is_some_and(|coach| coach.add_steals(score, steals))
    })
}

/// Answers a request, and returns where the reply is. [`reply_length`] says how long it is.
///
/// # Safety
/// As for [`take`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn handle(data: *mut u8, length: usize) -> *const u8 {
    let bytes = unsafe { take(data, length) };
    let request = String::from_utf8_lossy(&bytes);
    let reply = COACH.with_borrow(|coach| match coach {
        Some(coach) => coach.handle(&request),
        None => r#"{"error":"The coach hasn't started"}"#.to_owned(),
    });
    REPLY.set(reply);
    REPLY.with_borrow(|reply| reply.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn reply_length() -> usize {
    REPLY.with_borrow(String::len)
}
