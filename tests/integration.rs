// Integration tests

use amber::lexer;
use amber::parser::Parser;
use amber::semantic::SemanticAnalyzer;

/// Test that `syscall`, `alloc`, and `free` forms parse and pass semantic checks.
/// This verifies the new lowering/semantic signatures for syscall/alloc/free.
#[test]
fn syscall_and_alloc_free_semantic() {
    let src = r#"
    func main() -> i64 {
        i64 r = syscall(39, 0, 0, 0, 0, 0, 0);
        i64* p = alloc_bytes(10 * 8);
        i64 val = *(p + 2);
        free(p, 80);
        return r;
    }
    "#;
    let toks = lexer::lex(src).unwrap();
    let mut p = Parser::new(toks);
    let prog = p.parse_program().unwrap();
    let mut s = SemanticAnalyzer::new();
    assert!(s.analyze(&prog).is_ok());
}

/// A minimal i64-vector library implemented in Amber source (no compiler builtins for vector logic).
/// This test ensures such a library can be parsed and semantically validated by the compiler.
/// The implementation is intentionally simple: it initializes header (len/cap), performs a push
/// that only appends if capacity allows (no resize in this minimal example), and provides get/set.
#[test]
fn vec_i64_library_semantic() {
    let src = r#"
    func vec_i64_new(i64 cap) -> i64* {
        i64* p = alloc_bytes((cap + 2) * 8);
        *(p + 0) = 0;
        *(p + 1) = cap;
        return p;
    }

    func vec_i64_len(i64* v) -> i64 {
        return *(v + 0);
    }

    func vec_i64_cap(i64* v) -> i64 {
        return *(v + 1);
    }

    func vec_i64_push(i64* v, i64 val) -> i64* {
        i64 len = *(v + 0);
        i64 cap = *(v + 1);
        if len < cap {
            *(v + 2 + len) = val;
            *(v + 0) = len + 1;
            return v;
        } else {
            return v;
        }
    }

    func vec_i64_get(i64* v, i64 idx) -> i64 {
        return *(v + 2 + idx);
    }

    func vec_i64_set(i64* v, i64 idx, i64 val) -> void {
        *(v + 2 + idx) = val;
    }

    func main() -> i64 {
        i64* v = vec_i64_new(4);
        v = vec_i64_push(v, 10);
        i64 x = vec_i64_get(v, 0);
        return x;
    }
    "#;

    let toks = lexer::lex(src).unwrap();
    let mut p = Parser::new(toks);
    let prog = p.parse_program().unwrap();
    let mut s = SemanticAnalyzer::new();
    assert!(s.analyze(&prog).is_ok());
}

/// New test: simulate loading a dedicated stdlib file (`amber/stdlib/vec_i64.amb`)
/// and an example file (`amber/examples/vec_i64_example.amb`) by composing their
/// contents and ensuring the combined program parses and typechecks.
///
/// The stdlib here mirrors what would live in `amber/stdlib/vec_i64.amb` and the
/// example is what would live in `amber/examples/vec_i64_example.amb`.
#[test]
fn vec_i64_stdlib_and_example_semantic() {
    // This string represents the contents of amber/stdlib/vec_i64.amb
    let vec_stdlib = r#"
    // vec_i64 standard library (Amber source)
    // Layout: [len:i64, cap:i64, data...]
    func vec_i64_new(i64 cap) -> i64* {
        // allocate space for header (2 i64) + cap elements
        i64* p = alloc_bytes((cap + 2) * 8);
        *(p + 0) = 0;      // len = 0
        *(p + 1) = cap;    // cap
        return p;
    }

    func vec_i64_len(i64* v) -> i64 {
        return *(v + 0);
    }

    func vec_i64_cap(i64* v) -> i64 {
        return *(v + 1);
    }

    func vec_i64_push(i64* v, i64 val) -> i64* {
        i64 len = *(v + 0);
        i64 cap = *(v + 1);
        if len < cap {
            // store at data offset: header is 2, so first element is at +2
            *(v + 2 + len) = val;
            *(v + 0) = len + 1;
            return v;
        } else {
            // no resize in this simple stdlib, return original vector
            return v;
        }
    }

    func vec_i64_get(i64* v, i64 idx) -> i64 {
        return *(v + 2 + idx);
    }

    func vec_i64_set(i64* v, i64 idx, i64 val) -> void {
        *(v + 2 + idx) = val;
    }

    func vec_i64_free(i64* v) -> void {
        // Caller must know size: free expects pointer and size in bytes.
        i64 cap = *(v + 1);
        // total size = (cap + 2) * 8
        free(v, (cap + 2) * 8);
    }
    "#;

    // This string represents the contents of amber/examples/vec_i64_example.amb
    let vec_example = r#"
    // Example program that uses vec_i64 stdlib
    func main() -> i64 {
        i64* v = vec_i64_new(4);
        v = vec_i64_push(v, 10);
        v = vec_i64_push(v, 20);
        i64 a = vec_i64_get(v, 0);
        i64 b = vec_i64_get(v, 1);
        // return sum to exercise multiple reads
        return a + b;
    }
    "#;

    // Compose stdlib + example as if they were separate files loaded into the compiler.
    let combined = format!("{}\n\n{}", vec_stdlib, vec_example);

    let toks = lexer::lex(&combined).unwrap();
    let mut p = Parser::new(toks);
    let prog = p.parse_program().unwrap();
    let mut s = SemanticAnalyzer::new();
    assert!(s.analyze(&prog).is_ok());
}
