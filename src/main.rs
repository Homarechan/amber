use amber::*;

fn main() {
    // Basic CLI: amber <source-file>
    let args = std::env::args().collect::<Vec<_>>();
    if args.len() < 2 {
        amber::log::error("Usage: amber <source-file>");
        std::process::exit(1);
    }

    let path = &args[1];
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            amber::log::error(&format!("Failed to read {}: {}", path, e));
            std::process::exit(1);
        }
    };

    // Lex
    let tokens = match amber::lexer::lex(&src) {
        Ok(t) => t,
        Err(e) => {
            amber::log::error(&format!("Lex error: {}", e));
            std::process::exit(1);
        }
    };

    // Parse
    let prog = match amber::parser::Parser::new(tokens).parse_program() {
        Ok(p) => p,
        Err(e) => {
            // Parser::ParseError is a tuple struct containing a String
            amber::log::error(&format!("Parse error: {:?}", e));
            std::process::exit(1);
        }
    };

    // Semantic analysis
    let mut sem = amber::semantic::SemanticAnalyzer::new();
    if let Err(e) = sem.analyze(&prog) {
        amber::log::error(&format!("Semantic error: {}", e));
        std::process::exit(1);
    }

    // Code generation
    if cfg!(feature = "llvm") {
        // Emit LLVM IR when built with --features llvm
        #[cfg(feature = "llvm")]
        {
            let ir = crate::codegen_llvm::emit_llvm(&prog);
            // Emit only the raw LLVM IR so tools like llc can consume the output
            print!("{}", ir);
        }
    } else {
        // Fall back to the simple internal codegen (instruction list)
        let mut cg = amber::codegen::Codegen::new();
        cg.generate(&prog);
        for line in cg.into_strings() {
            println!("{}", line);
        }
    }
}
