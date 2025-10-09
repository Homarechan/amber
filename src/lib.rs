extern crate libc;
#[no_mangle]
pub extern "C" fn amber_syscall(
    num: i64,
    a1: i64,
    a2: i64,
    a3: i64,
    a4: i64,
    a5: i64,
    a6: i64,
) -> i64 {
    unsafe { libc::syscall(num, a1, a2, a3, a4, a5, a6) as i64 }
}
// Library entry point

pub mod ast;
pub mod codegen;
#[cfg(feature = "llvm")]
pub mod codegen_llvm;
pub mod error;
pub mod lexer;
pub mod log;
pub mod parser;
pub mod semantic;
pub mod util;
