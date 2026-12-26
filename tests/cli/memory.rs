//! Looks for a text in the memory of another process.

use std::os::windows::io::AsRawHandle;
use std::process::Child;

use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQueryEx,
};

/// The text is searched as UTF-8, which is how the program itself stores it.
pub fn contains_text(process: &Child, text: &str) -> bool {
    let mut address = 0;
    while let Some(region) = region_at(process, address) {
        let start = region.BaseAddress as usize;
        let is_readable = region.State == MEM_COMMIT && region.Protect & (PAGE_GUARD | PAGE_NOACCESS) == 0;
        if is_readable
            && read(process, start, region.RegionSize).windows(text.len()).any(|part| part == text.as_bytes())
        {
            return true;
        }
        address = start + region.RegionSize;
    }
    false
}

fn region_at(process: &Child, address: usize) -> Option<MEMORY_BASIC_INFORMATION> {
    let mut region = MEMORY_BASIC_INFORMATION::default();
    let size = size_of_val(&region);
    // SAFETY: the handle is open, and the region has the given size.
    let length = unsafe { VirtualQueryEx(process.as_raw_handle(), address as *const _, &mut region, size) };
    (length != 0).then_some(region)
}

fn read(process: &Child, start: usize, length: usize) -> Vec<u8> {
    let mut contents = vec![0; length];
    let mut copied = 0;
    // SAFETY: the handle is open, and the buffer has the given length.
    unsafe {
        ReadProcessMemory(
            process.as_raw_handle(),
            start as *const _,
            contents.as_mut_ptr().cast(),
            length,
            &mut copied,
        );
    }
    contents.truncate(copied);
    contents
}
