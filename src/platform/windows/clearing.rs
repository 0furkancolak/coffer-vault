//! On Unix, `run` turns this process into the command, and everything it had in memory is gone.
//! Windows cannot do that: this process waits for the command, so it has to clear its memory.

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;

/// Overwrites all memory that is given back, including the copies that the standard library and
/// other crates make. What was on the stack is not covered.
pub struct ClearingAllocator;

// SAFETY: every request goes to the system allocator unchanged. The default `realloc` uses the
// functions below, so memory that moves is cleared as well.
unsafe impl GlobalAlloc for ClearingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller keeps the rules of `GlobalAlloc`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: as above.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: the memory still belongs to the caller, who does not use it any more.
        unsafe {
            pointer.write_bytes(0, layout.size());
            // Keeps the compiler from leaving out a write that nobody seems to read.
            System.dealloc(black_box(pointer), layout);
        }
    }
}
