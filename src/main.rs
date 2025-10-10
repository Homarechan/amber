// intentionally not glob-importing the crate root; refer to compiler items with `amber::...`

fn main() {
    // CLI: amber [--libpath <path>]... <source-file>
    let args = std::env::args().collect::<Vec<_>>();
    if args.len() < 2 {
        amber::log::error("Usage: amber [--libpath path] <source-file>");
        std::process::exit(1);
    }

    // Collect lib paths and determine the source file.
    let mut libpaths: Vec<String> = Vec::new();
    let mut src_path: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        let a = &args[i];
        if a == "--libpath" {
            if i + 1 >= args.len() {
                amber::log::error("Expected argument after --libpath");
                std::process::exit(1);
            }
            libpaths.push(args[i + 1].clone());
            i += 2;
        } else if a.starts_with("--libpath=") {
            libpaths.push(a["--libpath=".len()..].to_string());
            i += 1;
        } else if a.starts_with('-') {
            amber::log::error(&format!("Unknown option: {}", a));
            std::process::exit(1);
        } else {
            // first non-option argument is source file
            if src_path.is_none() {
                src_path = Some(a.clone());
            }
            i += 1;
        }
    }

    let path = match src_path {
        Some(p) => p,
        None => {
            amber::log::error("Usage: amber [--libpath path] <source-file>");
            std::process::exit(1);
        }
    };

    let src = match std::fs::read_to_string(&path) {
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

    // Determine base_dir (parent directory of the source file) to help resolve relative imports.
    let base_dir = std::path::Path::new(&path)
        .parent()
        .map(|p| p.to_string_lossy().into_owned());

    // Parse using Parser::with_search_paths so imports can be resolved using --libpath and base_dir.
    let mut parser = amber::parser::Parser::with_search_paths(tokens, base_dir, libpaths);
    let prog = match parser.parse_program() {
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
            // Call the public library path so the binary can reference the module
            // exposed by the crate root when the llvm feature is enabled.
            let ir = amber::codegen_llvm::emit_llvm(&prog);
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
