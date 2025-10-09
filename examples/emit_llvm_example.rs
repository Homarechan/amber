fn main() {
    // Build a minimal empty program and call the LLVM emitter stub.
    #[warn(unused_variables)]
    let prog = amber::ast::Program {
        functions: Vec::new(),
    };

    #[cfg(feature = "llvm")]
    {
        let s = amber::codegen_llvm::emit_llvm(&prog);
        println!("LLVM module:\n{}", s);
    }

    #[cfg(not(feature = "llvm"))]
    {
        println!("LLVM feature not enabled; build with --features llvm to run the example.");
    }
}
