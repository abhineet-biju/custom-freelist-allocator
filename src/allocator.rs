#![allow(dead_code)]

struct NonNull<T> {
    ptr: *mut T,
}

impl<T> NonNull<T> {
    fn new(ptr: *mut T) -> Option<Self> {
        if ptr.is_null() {
            return None;
        }

        Some(Self { ptr })
    }

    fn as_ptr(&self) -> *mut T {
        self.ptr
    }
}

struct MemRegion {
    base: NonNull<u8>,
    len: usize,
}

impl MemRegion {
    fn new(bytes: usize) -> Result<Self, AllocError> {
        if bytes == 0 || bytes > isize::MAX as usize {
            return Err(AllocError::InvalidBytes);
        }

        let raw_ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                bytes,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_ANONYMOUS | libc::MAP_PRIVATE,
                -1,
                0,
            )
        };

        if raw_ptr == libc::MAP_FAILED {
            return Err(AllocError::MappingFailed);
        }

        let Some(base) = NonNull::new(raw_ptr.cast()) else {
            unsafe {
                libc::munmap(raw_ptr, bytes);
            }

            return Err(AllocError::MappingFailed);
        };

        // We now have a valid mapping to memory
        Ok(Self { base, len: bytes })
    }
}

impl Drop for MemRegion {
    fn drop(&mut self) {
        unsafe {
            libc::munmap(self.base.as_ptr().cast(), self.len);
        }
    }
}

#[derive(Debug)]
pub enum AllocError {
    InvalidBytes,
    MappingFailed,
}
