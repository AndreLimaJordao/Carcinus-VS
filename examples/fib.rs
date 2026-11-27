#![no_std]
#![no_main]

#[no_mangle]
pub extern "C" fn _start() -> u32 {
    let (mut a, mut b) = (0u32, 1u32);
    for _ in 0..10 {
        let next = a.wrapping_add(b);
        a = b;
        b = next;
    }
    a // Retorna 55 em x10 (a0)
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }