use custom_allocator::allocator;
use custom_allocator::allocator::Layout;

fn main() -> Result<(), allocator::AllocError> {
    let mut allocator = allocator::Allocator::new(10 * 1024)?;

    println!(
        "Initial memory region size: {}",
        allocator.total_mem_space()
    );

    let layout1 = Layout::new(std::mem::size_of::<u64>(), std::mem::align_of::<u64>())?;
    let layout2 = Layout::new(std::mem::size_of::<u32>(), std::mem::align_of::<u32>())?;

    let mut allocation1 = allocator.alloc(layout1)?;
    println!(
        "Free bytes after first allocation: {}",
        allocator.free_bytes()
    );
    let mut allocation2 = allocator.alloc(layout2)?;
    println!(
        "Free bytes after second allocation: {}",
        allocator.free_bytes()
    );

    unsafe {
        allocation1.get_ptr().write(101);
        allocation2.get_ptr().write(202);
    }

    allocator.dealloc(allocation2);
    allocator.dealloc(allocation1);

    assert!(allocator.total_mem_space() == allocator.free_bytes());

    println!("Allocator process complete!");

    Ok(())
}
