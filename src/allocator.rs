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

pub struct Layout {
    size: usize,
    align: usize,
}

impl Layout {
    pub fn new(size: usize, align: usize) -> Result<Self, AllocError> {
        if !align.is_power_of_two() || size == 0 {
            return Err(AllocError::InvalidBytes);
        }

        Ok(Self { size, align })
    }
}

#[derive(Clone, Copy)]
struct FreeBlock {
    offset: usize,
    size: usize,
}

pub struct Allocation {
    ptr: NonNull<u8>,
    offset: usize,
    size: usize,
}

impl Allocation {
    pub fn get_ptr(&mut self) -> *mut u8 {
        self.ptr.as_ptr()
    }

    pub fn get_size(&mut self) -> usize {
        self.size
    }
}

pub struct Allocator {
    mem: MemRegion,
    free_blocks: Vec<FreeBlock>,
}

impl Allocator {
    pub fn new(size: usize) -> Result<Self, AllocError> {
        let mem = MemRegion::new(size)?;
        let free_blocks = vec![FreeBlock { offset: 0, size }];

        Ok(Self { mem, free_blocks })
    }

    pub fn alloc(&mut self, layout: Layout) -> Result<Allocation, AllocError> {
        let base = self.mem.base.as_ptr();

        for i in 0..self.free_blocks.len() {
            let block = self.free_blocks[i];

            let block_ptr = base.wrapping_add(block.offset);
            let padding = block_ptr.align_offset(layout.align);
            let block_size = block.size;

            if padding > block_size || block_size - padding < layout.size {
                continue;
            }

            // We not have a free block available
            // Return the Allocation, then if there is extra space
            // we have to create fresh free blocks.

            let prefix_space = padding;
            let start = block.offset + prefix_space;
            let end = start + layout.size;
            let suffix_space = block.offset + block_size - end;

            if prefix_space > 0 && suffix_space > 0 {
                self.free_blocks.reserve(1);
            }

            // Remove the free block that we're using
            self.free_blocks.remove(i);

            if suffix_space > 0 {
                self.free_blocks.insert(
                    i,
                    FreeBlock {
                        offset: end,
                        size: suffix_space,
                    },
                );
            }

            if prefix_space > 0 {
                self.free_blocks.insert(
                    i,
                    FreeBlock {
                        offset: block.offset,
                        size: prefix_space,
                    },
                );
            }

            let allocation_ptr =
                NonNull::new(block_ptr.wrapping_add(padding)).ok_or(AllocError::MappingFailed)?;

            return Ok(Allocation {
                ptr: allocation_ptr,
                offset: start,
                size: layout.size,
            });
        }
        Err(AllocError::MappingFailed)
    }

    pub fn dealloc(&mut self, allocation: Allocation) {
        let index = self
            .free_blocks
            .partition_point(|block| block.offset < allocation.offset);

        self.free_blocks.insert(
            index,
            FreeBlock {
                offset: allocation.offset,
                size: allocation.size,
            },
        );

        self.coalesce();
    }

    fn coalesce(&mut self) {
        let mut i = 0;
        while i + 1 < self.free_blocks.len() {
            let left_block = self.free_blocks[i];
            let right_block = self.free_blocks[i + 1];

            if left_block.offset + left_block.size == right_block.offset {
                self.free_blocks[i].size += self.free_blocks[i + 1].size;
                self.free_blocks.remove(i + 1);
            } else {
                i += 1;
            }
        }
    }

    pub fn total_mem_space(&self) -> usize {
        self.mem.len
    }

    pub fn free_bytes(&self) -> usize {
        let mut free_bytes = 0;
        for block in &self.free_blocks {
            free_bytes += block.size;
        }

        free_bytes
    }
}

#[derive(Debug)]
pub enum AllocError {
    InvalidBytes,
    MappingFailed,
}
