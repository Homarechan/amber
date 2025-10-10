#![cfg(feature = "llvm")]

use crate::ast::*;
use inkwell::builder::Builder;
use inkwell::context::Context;
use inkwell::module::Module;
use inkwell::types::{BasicMetadataTypeEnum, BasicTypeEnum, IntType};
use inkwell::values::{BasicValue, BasicValueEnum, FunctionValue, PointerValue};
use inkwell::AddressSpace;
use inkwell::IntPredicate;
use std::collections::HashMap;

pub struct LLVMCodegen<'ctx> {
    pub context: &'ctx Context,
    pub module: Module<'ctx>,
    pub builder: Builder<'ctx>,
    pub i64_type: IntType<'ctx>,
    // Pointer to the alloca that stores a named local
    pub locals: HashMap<String, PointerValue<'ctx>>,
    // The declared element/basic type for each local (so loads can use the correct type).
    pub locals_types: HashMap<String, BasicTypeEnum<'ctx>>,
    pub string_globals: HashMap<String, PointerValue<'ctx>>,
}

impl<'ctx> LLVMCodegen<'ctx> {
    pub fn new(context: &'ctx Context, module_name: &str) -> Self {
        let module = context.create_module(module_name);
        let builder = context.create_builder();
        let i64_type = context.i64_type();
        Self {
            context,
            module,
            builder,
            i64_type,
            locals: HashMap::new(),
            locals_types: HashMap::new(),
            string_globals: HashMap::new(),
        }
    }

    // Helper: map AST Type -> BasicTypeEnum for LLVM (we model i64 and i64* for pointers/arrays).
    fn llvm_basic_type(&self, ty: &Type) -> BasicTypeEnum<'ctx> {
        match ty {
            Type::Ident(s) if s == "i64" => self.i64_type.into(),
            // treat arrays and pointers as i64* for now (library-level layout works with i64 pointers)
            Type::Pointer(_) => self.i64_type.ptr_type(AddressSpace::from(0)).into(),
            Type::Array(_) => self.i64_type.ptr_type(AddressSpace::from(0)).into(),
            // void has no BasicType; callers must handle void specially
            _ => self.i64_type.into(),
        }
    }

    fn llvm_meta_type(&self, ty: &Type) -> BasicMetadataTypeEnum<'ctx> {
        self.llvm_basic_type(ty).into()
    }

    pub fn compile_program(&mut self, prog: &Program) {
        // declare functions first using actual AST types
        for f in &prog.functions {
            let param_types: Vec<BasicMetadataTypeEnum> = f
                .params
                .iter()
                .map(|p| self.llvm_meta_type(&p.ty))
                .collect();

            // Build function signature according to return type in AST.
            // For `void` return use context.void_type(), otherwise use i64 or pointer types as needed.
            let fn_type = match &f.return_type {
                Type::Ident(s) if s == "void" => {
                    self.context.void_type().fn_type(&param_types[..], false)
                }
                Type::Ident(s) if s == "i64" => self.i64_type.fn_type(&param_types[..], false),
                Type::Pointer(_) | Type::Array(_) => {
                    // represent pointer/array returns as i64* for now
                    let i64ptr = self.i64_type.ptr_type(AddressSpace::from(0));
                    i64ptr.fn_type(&param_types[..], false)
                }
                _ => {
                    // fallback to i64 return
                    self.i64_type.fn_type(&param_types[..], false)
                }
            };
            self.module.add_function(&f.name, fn_type, None);
        }

        // define functions
        for f in &prog.functions {
            self.compile_function(f);
        }
    }

    fn create_entry_alloca(
        &self,
        function: FunctionValue<'ctx>,
        name: &str,
        ty: BasicTypeEnum<'ctx>,
    ) -> PointerValue<'ctx> {
        let entry = function
            .get_first_basic_block()
            .expect("function has entry");
        let builder = self.context.create_builder();
        match entry.get_first_instruction() {
            Some(instr) => builder.position_before(&instr),
            None => builder.position_at_end(entry),
        }
        builder.build_alloca(ty, name).expect("alloca")
    }

    fn compile_function(&mut self, func: &FunctionDef) {
        self.locals.clear();
        let function = self
            .module
            .get_function(&func.name)
            .expect("function declared");
        let entry = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(entry);

        // params -> allocas
        for (i, p) in func.params.iter().enumerate() {
            let param = function.get_nth_param(i as u32).unwrap();
            param.set_name(&p.name);
            let bt = self.llvm_basic_type(&p.ty);
            let alloca = self.create_entry_alloca(function, &p.name, bt);
            let _ = self
                .builder
                .build_store(alloca, param)
                .expect("store param");
            // Remember the alloca so later loads/stores refer to it.
            self.locals.insert(p.name.clone(), alloca);
            // Also remember the declared element/basic type for this local.
            self.locals_types.insert(p.name.clone(), bt);
        }

        self.compile_block(&func.body, function);

        // Ensure every basic block in the function has a terminator. Some control-flow
        // paths (for/if lowering, etc.) may leave blocks without terminators; LLVM
        // requires each basic block to be terminated. Iterate the basic blocks and
        // insert an appropriate terminator (return or unreachable) where missing.
        let mut bb_opt = function.get_first_basic_block();
        while let Some(bb) = bb_opt {
            if bb.get_terminator().is_none() {
                // Position the builder at the end of the block to insert terminator.
                self.builder.position_at_end(bb);

                // Choose a suitable terminator matching the function's return type.
                match function.get_type().get_return_type() {
                    Some(ret_ty) => {
                        if ret_ty.is_pointer_type() {
                            // pointer return: return null pointer
                            let nullptr = ret_ty.into_pointer_type().const_null();
                            let _ = self.builder.build_return(Some(&nullptr));
                        } else {
                            // integer (i64) or other non-void return: return 0
                            let zero = self.i64_type.const_int(0, false);
                            let _ = self.builder.build_return(Some(&zero));
                        }
                    }
                    None => {
                        // void return: insert a void return
                        let _ = self.builder.build_return(None);
                    }
                }
            }
            bb_opt = bb.get_next_basic_block();
        }
    }

    fn compile_block(&mut self, block: &Block, function: FunctionValue<'ctx>) {
        for stmt in &block.statements {
            self.compile_statement(stmt, function);
        }
    }

    fn compile_statement(&mut self, stmt: &Statement, function: FunctionValue<'ctx>) {
        match stmt {
            Statement::VarDecl { ty, name, expr } => {
                let val = self.compile_expression(expr, function);
                let bt = self.llvm_basic_type(ty);
                let alloca = self.create_entry_alloca(function, name, bt);
                let _ = self.builder.build_store(alloca, val);
                self.locals.insert(name.clone(), alloca);
                // Remember the element/basic type associated with this local variable.
                self.locals_types.insert(name.clone(), bt);
            }
            Statement::Return(expr) => {
                let val = self.compile_expression(expr, function);
                let _ = self.builder.build_return(Some(&val));
            }
            Statement::Expr(e) => {
                let _ = self.compile_expression(e, function);
            }
            Statement::If {
                cond,
                then_block,
                else_block,
            } => {
                let parent = function;
                let then_bb = self.context.append_basic_block(parent, "then");
                let else_bb = self.context.append_basic_block(parent, "else");

                // Do a conditional branch to the two blocks. We will create the
                // continuation block only if needed (i.e. at least one branch
                // falls through).
                let cond_val = self.compile_expression(cond, parent);
                let zero = self.i64_type.const_int(0, false);
                let cond_cmp = self
                    .builder
                    .build_int_compare(IntPredicate::NE, cond_val.into_int_value(), zero, "ifcond")
                    .expect("icmp");
                let _ = self
                    .builder
                    .build_conditional_branch(cond_cmp, then_bb, else_bb)
                    .expect("cond br");

                // Track whether we need a continuation block (created lazily).
                let mut cont_bb: Option<inkwell::basic_block::BasicBlock<'ctx>> = None;

                // THEN branch
                self.builder.position_at_end(then_bb);
                self.compile_block(then_block, parent);
                // If then did not terminate, it must branch to the continuation.
                if self
                    .builder
                    .get_insert_block()
                    .and_then(|b| b.get_terminator())
                    .is_none()
                {
                    let cb = match cont_bb {
                        Some(b) => b,
                        None => {
                            let new_cb = self.context.append_basic_block(parent, "ifcont");
                            cont_bb = Some(new_cb);
                            new_cb
                        }
                    };
                    let _ = self.builder.build_unconditional_branch(cb);
                }

                // ELSE branch
                self.builder.position_at_end(else_bb);
                if let Some(eb) = else_block {
                    self.compile_block(eb, parent);
                }
                // If else did not terminate, ensure it branches to the same continuation.
                if self
                    .builder
                    .get_insert_block()
                    .and_then(|b| b.get_terminator())
                    .is_none()
                {
                    let cb = match cont_bb {
                        Some(b) => b,
                        None => {
                            let new_cb = self.context.append_basic_block(parent, "ifcont");
                            cont_bb = Some(new_cb);
                            new_cb
                        }
                    };
                    let _ = self.builder.build_unconditional_branch(cb);
                }

                // If we created a continuation block, position the builder at its end
                // so subsequent code is appended there. If not, both branches returned
                // or otherwise terminated and no continuation is necessary.
                if let Some(cb) = cont_bb {
                    self.builder.position_at_end(cb);
                }
            }
            Statement::For { .. } => {}
            Statement::Free(expr) => {
                // Lower free expression: compile the expression to ensure any side-effects
                // (the actual free call lowering is handled in `compile_expression` when
                // free(...) appears as a Call).
                let _ = self.compile_expression(expr, function);
            }
            Statement::Assign { target, expr } => {
                // Compile RHS once
                let rhs = self.compile_expression(expr, function);

                match target {
                    AssignTarget::Ident(name) => {
                        // Store into a named local: find the alloca recorded in `self.locals`.
                        if let Some(alloca) = self.locals.get(name) {
                            let _ = self.builder.build_store(*alloca, rhs);
                        } else {
                            panic!("unknown variable {}", name);
                        }
                    }

                    AssignTarget::Deref(inner_expr) => {
                        // `inner_expr` is the expression inside the dereference, e.g. for
                        // `*(v + 2 + i) = val` the parser produced `AssignTarget::Deref(Expression::Pointer(...))`.
                        // We need the address to store into, not the loaded value.
                        // If the inner was created via the `*` primary, it will be an Expression::Pointer(inner).
                        // Compile the inner to obtain an address (which may be a pointer or an integer).
                        let addr_val = match &**inner_expr {
                            Expression::Pointer(ptr_inner) => {
                                // Compile the inner expression (the pointer-producing expression).
                                self.compile_expression(ptr_inner, function)
                            }
                            // Fallback: compile the expression directly (may already be a pointer)
                            _ => self.compile_expression(inner_expr, function),
                        };

                        // If we received an integer address, convert it to an i64* pointer first.
                        if addr_val.is_pointer_value() {
                            let addr_ptr = addr_val.into_pointer_value();
                            let _ = self.builder.build_store(addr_ptr, rhs);
                        } else if addr_val.is_int_value() {
                            let i64ptr = self.i64_type.ptr_type(AddressSpace::from(0));
                            let addr_ptr = self
                                .builder
                                .build_int_to_ptr(addr_val.into_int_value(), i64ptr, "int_to_ptr")
                                .expect("int_to_ptr");
                            let _ = self.builder.build_store(addr_ptr, rhs);
                        } else {
                            panic!("deref assignment: unsupported address value");
                        }
                    }
                }
            }
        }
    }

    fn compile_expression(
        &mut self,
        expr: &Expression,
        function: FunctionValue<'ctx>,
    ) -> BasicValueEnum<'ctx> {
        match expr {
            Expression::Number(n) => {
                let v = n.parse::<i64>().unwrap_or(0) as u64;
                self.i64_type.const_int(v, false).into()
            }
            Expression::StringLiteral(s) => {
                if let Some(gv_ptr) = self.string_globals.get(s) {
                    return (*gv_ptr).as_basic_value_enum();
                }

                let bytes = s.as_bytes();
                // Create a constant global array containing the NUL-terminated string.
                let const_arr = self.context.const_string(bytes, true);
                let arrt = const_arr.get_type();
                let gv = self.module.add_global(arrt, None, "str");
                gv.set_initializer(&const_arr);
                gv.set_constant(true);
                // Cast the global's pointer to an i64* so string literals are represented
                // as word-pointer values in our lowering (matches semantic i64* for strings).
                let raw_ptr = gv.as_pointer_value();
                let i64ptr = self.i64_type.ptr_type(AddressSpace::from(0));
                // Build a pointer cast from the array pointer to i64*
                // `build_pointer_cast` can fail (returns a Result), so unwrap here to get the PointerValue.
                let casted = self
                    .builder
                    .build_pointer_cast(raw_ptr, i64ptr, "str_i64ptr")
                    .expect("pointer cast failed");
                self.string_globals.insert(s.clone(), casted);
                casted.as_basic_value_enum()
            }
            Expression::Ident(name) => {
                if let Some(ptr) = self.locals.get(name) {
                    // Use the recorded declared/basic element type for this local when loading.
                    // Fall back to i64 if the local's type wasn't recorded.
                    let elem_ty = self
                        .locals_types
                        .get(name)
                        .cloned()
                        .unwrap_or(self.i64_type.into());
                    self.builder.build_load(elem_ty, *ptr, name).expect("load")
                } else {
                    panic!("unknown variable {}", name);
                }
            }
            Expression::ArrayLiteral(vs) => {
                let n = vs.len() as u64;
                let elem_ty = self.i64_type;
                // alloca for array: i64* arr = alloca i64, i64 n
                let arr_ptr = self
                    .builder
                    .build_array_alloca(elem_ty, elem_ty.const_int(n, false), "arralloc")
                    .expect("array alloc");
                for (i, e) in vs.iter().enumerate() {
                    let val = self.compile_expression(e, function);
                    let idx = self.i64_type.const_int(i as u64, false);
                    let gep = unsafe { self.builder.build_gep(elem_ty, arr_ptr, &[idx], "arridx") }
                        .expect("gep");
                    let _ = self.builder.build_store(gep, val).expect("store elem");
                }
                arr_ptr.as_basic_value_enum()
            }
            Expression::BinaryOp { op, lhs, rhs } => {
                let l = self.compile_expression(lhs, function);
                let r = self.compile_expression(rhs, function);
                match op {
                    BinOp::Add => {
                        // Handle pointer + int (and int + pointer) via GEP; fall back to integer add.
                        if l.is_pointer_value() && !r.is_pointer_value() {
                            let ptr = l.into_pointer_value();
                            let idx = r.into_int_value();
                            let gep = unsafe {
                                self.builder
                                    .build_gep(self.i64_type, ptr, &[idx], "ptr_add")
                            }
                            .expect("gep");
                            gep.as_basic_value_enum()
                        } else if !l.is_pointer_value() && r.is_pointer_value() {
                            // int + ptr => ptr + int
                            let ptr = r.into_pointer_value();
                            let idx = l.into_int_value();
                            let gep = unsafe {
                                self.builder
                                    .build_gep(self.i64_type, ptr, &[idx], "ptr_add")
                            }
                            .expect("gep");
                            gep.as_basic_value_enum()
                        } else if l.is_pointer_value() && r.is_pointer_value() {
                            // pointer + pointer -> convert to integers, add, then int_to_ptr
                            let lint = self
                                .builder
                                .build_ptr_to_int(
                                    l.into_pointer_value(),
                                    self.i64_type,
                                    "ptr_to_int",
                                )
                                .expect("ptrtoint");
                            let rint = self
                                .builder
                                .build_ptr_to_int(
                                    r.into_pointer_value(),
                                    self.i64_type,
                                    "ptr_to_int",
                                )
                                .expect("ptrtoint");
                            let sum = self
                                .builder
                                .build_int_add(lint, rint, "addtmp")
                                .expect("add");
                            let i64ptr = self.i64_type.ptr_type(AddressSpace::from(0));
                            let ptrv = self
                                .builder
                                .build_int_to_ptr(sum, i64ptr, "int_to_ptr")
                                .expect("int_to_ptr");
                            ptrv.as_basic_value_enum()
                        } else {
                            // both integers
                            self.builder
                                .build_int_add(l.into_int_value(), r.into_int_value(), "addtmp")
                                .expect("add")
                                .into()
                        }
                    }
                    BinOp::Sub => {
                        // Handle pointer - int => GEP with negated index.
                        // Handle pointer - pointer => difference in elements (div by element size).
                        if l.is_pointer_value() && !r.is_pointer_value() {
                            let ptr = l.into_pointer_value();
                            let idx = r.into_int_value();
                            let neg = self.builder.build_int_neg(idx, "negidx").expect("neg");
                            let gep = unsafe {
                                self.builder
                                    .build_gep(self.i64_type, ptr, &[neg], "ptr_sub")
                            }
                            .expect("gep");
                            gep.as_basic_value_enum()
                        } else if l.is_pointer_value() && r.is_pointer_value() {
                            // compute (ptr1 - ptr2) / sizeof(i64)
                            let lp = l.into_pointer_value();
                            let rp = r.into_pointer_value();
                            let lint = self
                                .builder
                                .build_ptr_to_int(lp, self.i64_type, "ptr_to_int")
                                .expect("ptrtoint");
                            let rint = self
                                .builder
                                .build_ptr_to_int(rp, self.i64_type, "ptr_to_int")
                                .expect("ptrtoint");
                            let sub = self
                                .builder
                                .build_int_sub(lint, rint, "ptrdiff")
                                .expect("sub");
                            let eight = self.i64_type.const_int(8, false);
                            let diff = self
                                .builder
                                .build_int_signed_div(sub, eight, "ptrdiff_elem")
                                .expect("div");
                            diff.into()
                        } else {
                            // both integers
                            self.builder
                                .build_int_sub(l.into_int_value(), r.into_int_value(), "subtmp")
                                .expect("sub")
                                .into()
                        }
                    }
                    BinOp::Mul => self
                        .builder
                        .build_int_mul(l.into_int_value(), r.into_int_value(), "multmp")
                        .expect("mul")
                        .into(),
                    BinOp::Div => self
                        .builder
                        .build_int_signed_div(l.into_int_value(), r.into_int_value(), "divtmp")
                        .expect("div")
                        .into(),
                    BinOp::Lt => {
                        let cmp = self
                            .builder
                            .build_int_compare(
                                IntPredicate::SLT,
                                l.into_int_value(),
                                r.into_int_value(),
                                "lttmp",
                            )
                            .expect("icmp");
                        self.builder
                            .build_int_z_extend(cmp, self.i64_type, "booltoint")
                            .expect("zext")
                            .into()
                    }
                    BinOp::Gt => {
                        let cmp = self
                            .builder
                            .build_int_compare(
                                IntPredicate::SGT,
                                l.into_int_value(),
                                r.into_int_value(),
                                "gttmp",
                            )
                            .expect("icmp");
                        self.builder
                            .build_int_z_extend(cmp, self.i64_type, "booltoint")
                            .expect("zext")
                            .into()
                    }
                    BinOp::Eq => {
                        let cmp = self
                            .builder
                            .build_int_compare(
                                IntPredicate::EQ,
                                l.into_int_value(),
                                r.into_int_value(),
                                "eqtmp",
                            )
                            .expect("icmp");
                        self.builder
                            .build_int_z_extend(cmp, self.i64_type, "booltoint")
                            .expect("zext")
                            .into()
                    }
                    BinOp::Ne => {
                        let cmp = self
                            .builder
                            .build_int_compare(
                                IntPredicate::NE,
                                l.into_int_value(),
                                r.into_int_value(),
                                "netmp",
                            )
                            .expect("icmp");
                        self.builder
                            .build_int_z_extend(cmp, self.i64_type, "booltoint")
                            .expect("zext")
                            .into()
                    }
                    _ => unimplemented!("binop {:?} not implemented", op),
                }
            }
            Expression::UnaryOp { op, expr } => {
                let v = self.compile_expression(expr, function);
                match op {
                    UnOp::Plus => v,
                    UnOp::Minus => self
                        .builder
                        .build_int_neg(v.into_int_value(), "negtmp")
                        .expect("neg")
                        .into(),
                    UnOp::Not => {
                        let zero = self.i64_type.const_int(0, false);
                        let cmp = self
                            .builder
                            .build_int_compare(IntPredicate::EQ, v.into_int_value(), zero, "nottmp")
                            .expect("icmp");
                        self.builder
                            .build_int_z_extend(cmp, self.i64_type, "booltoint")
                            .expect("zext")
                            .into()
                    }
                    _ => unimplemented!("unop {:?} not implemented", op),
                }
            }
            Expression::Call { func, args } => {
                // Special-case lowering:
                // - syscall(...) -> amber_syscall(...)
                // - alloc_bytes(n) -> use mmap via amber_syscall(SYS_mmap, ...)
                // - alloc(type_placeholder, n) -> wrapper that calls alloc_bytes(n * 8)
                // - free(ptr, size?) -> use munmap via amber_syscall(SYS_munmap, ptr, size, ...)
                if func == "syscall" {
                    // syscall(number, arg1, arg2, arg3, arg4, arg5, arg6)
                    let mut compiled = Vec::new();
                    for a in args {
                        compiled.push(self.compile_expression(a, function));
                    }
                    // Fill missing args with 0
                    let mut args_meta = vec![self.i64_type.const_int(0, false).into(); 7];
                    for (i, v) in compiled.iter().enumerate().take(7) {
                        // If argument is a pointer, convert to i64 via ptrtoint to match syscall ABI
                        let val = if v.is_pointer_value() {
                            let pv = v.into_pointer_value();
                            self.builder
                                .build_ptr_to_int(pv, self.i64_type, "ptr_to_int")
                                .expect("ptrtoint")
                                .into()
                        } else {
                            *v
                        };
                        args_meta[i] = val;
                    }
                    let amber_syscall = self
                        .module
                        .get_function("amber_syscall")
                        .expect("amber_syscall not declared");
                    let args_meta = args_meta.iter().map(|v| (*v).into()).collect::<Vec<_>>();
                    let call = self
                        .builder
                        .build_call(amber_syscall, &args_meta[..], "syscall_call")
                        .expect("amber_syscall call");
                    match call.try_as_basic_value().left() {
                        Some(v) => v,
                        None => self.i64_type.const_int(0, false).into(),
                    }
                } else if func == "alloc_bytes" {
                    // alloc_bytes(n) -> use mmap syscall to allocate n bytes
                    let mut compiled = Vec::new();
                    for a in args {
                        compiled.push(self.compile_expression(a, function));
                    }
                    let nval = compiled
                        .get(0)
                        .cloned()
                        .unwrap_or(self.i64_type.const_int(0, false).into());
                    let nint = nval.into_int_value();
                    // Prepare amber_syscall args for mmap:
                    // SYS_mmap = 9 on x86_64 Linux
                    let sys_mmap = self.i64_type.const_int(9, false);
                    let addr = self.i64_type.const_int(0, false);
                    let prot = self.i64_type.const_int(3, false); // PROT_READ|PROT_WRITE
                    let flags = self.i64_type.const_int(34, false); // MAP_PRIVATE|MAP_ANONYMOUS (2|32)
                    let fd = self.i64_type.const_int((-1i64) as u64, false);
                    let offset = self.i64_type.const_int(0, false);
                    let amber_syscall = self
                        .module
                        .get_function("amber_syscall")
                        .expect("amber_syscall not declared");
                    let args_meta = [
                        sys_mmap.into(),
                        addr.into(),
                        nint.into(),
                        prot.into(),
                        flags.into(),
                        fd.into(),
                        offset.into(),
                    ];
                    let call = self
                        .builder
                        .build_call(amber_syscall, &args_meta[..], "mmap_call")
                        .expect("amber_syscall mmap call");
                    // amber_syscall returns i64; convert to pointer i64* for pointer-typed uses
                    let ret = match call.try_as_basic_value().left() {
                        Some(v) => v.into_int_value(),
                        None => self.i64_type.const_int(0, false),
                    };
                    let i64ptr = self.i64_type.ptr_type(inkwell::AddressSpace::from(0));
                    let ptrv = self
                        .builder
                        .build_int_to_ptr(ret, i64ptr, "int_to_ptr")
                        .expect("int_to_ptr");
                    ptrv.as_basic_value_enum()
                } else if func == "alloc" {
                    // alloc(type_placeholder, n) -> wrapper: compute bytes = n * 8 and call alloc_bytes(bytes)
                    let mut compiled = Vec::new();
                    for a in args {
                        compiled.push(self.compile_expression(a, function));
                    }
                    // n (count) is the second arg; if missing, use 0
                    let nval = compiled
                        .get(1)
                        .cloned()
                        .unwrap_or(self.i64_type.const_int(0, false).into());
                    let nint = nval.into_int_value();
                    let eight = self.i64_type.const_int(8, false);
                    let bytes = self
                        .builder
                        .build_int_mul(nint, eight, "alloc_bytes_to_request")
                        .unwrap();
                    let alloc_bytes_fn = self
                        .module
                        .get_function("alloc_bytes")
                        .expect("alloc_bytes not declared");
                    let call = self
                        .builder
                        .build_call(alloc_bytes_fn, &[bytes.into()], "alloc_bytes_call")
                        .expect("alloc_bytes call");
                    match call.try_as_basic_value().left() {
                        Some(v) => v,
                        None => self.i64_type.const_int(0, false).into(),
                    }
                } else if func == "free" {
                    // free(ptr) or free(ptr, size)
                    let mut compiled = Vec::new();
                    for a in args {
                        compiled.push(self.compile_expression(a, function));
                    }
                    let ptrval = compiled
                        .get(0)
                        .cloned()
                        .unwrap_or(self.i64_type.const_int(0, false).into());
                    // size may be provided as second arg
                    let sizeval = compiled
                        .get(1)
                        .cloned()
                        .unwrap_or(self.i64_type.const_int(0, false).into());
                    // SYS_munmap = 11 on x86_64 Linux
                    let sys_munmap = self.i64_type.const_int(11, false);
                    let zero = self.i64_type.const_int(0, false);
                    let amber_syscall = self
                        .module
                        .get_function("amber_syscall")
                        .expect("amber_syscall not declared");
                    let args_meta = [
                        sys_munmap.into(),
                        ptrval.into(),
                        sizeval.into(),
                        zero.into(),
                        zero.into(),
                        zero.into(),
                        zero.into(),
                    ];
                    let _ = self
                        .builder
                        .build_call(amber_syscall, &args_meta[..], "munmap_call");
                    // free returns void; return 0 as placeholder
                    self.i64_type.const_int(0, false).into()
                } else {
                    let mut compiled = Vec::new();
                    for a in args {
                        compiled.push(self.compile_expression(a, function));
                    }
                    let callee = self.module.get_function(func).expect("unknown function");
                    let args_meta = compiled.iter().map(|v| (*v).into()).collect::<Vec<_>>();
                    let call = self
                        .builder
                        .build_call(callee, &args_meta[..], "calltmp")
                        .expect("call");
                    match call.try_as_basic_value().left() {
                        Some(v) => v,
                        None => self.i64_type.const_int(0, false).into(),
                    }
                }
            }
            Expression::Pointer(inner) => {
                let pv = self.compile_expression(inner, function);
                // Tolerate either a pointer value or an integer address.
                // If we got an integer, convert it to an i64* before loading.
                if pv.is_pointer_value() {
                    // We model pointer element types as i64 for the current lowering. Use i64 as
                    // the element type to load from arbitrary pointer values produced by codegen.
                    let ptrv = pv.into_pointer_value();
                    let elem_ty: BasicTypeEnum<'ctx> = self.i64_type.into();
                    self.builder
                        .build_load(elem_ty, ptrv, "deref")
                        .expect("deref")
                } else if pv.is_int_value() {
                    // Convert integer address to an i64* pointer, and load an i64 from it.
                    let i64ptr = self.i64_type.ptr_type(AddressSpace::from(0));
                    let ptrv = self
                        .builder
                        .build_int_to_ptr(pv.into_int_value(), i64ptr, "int_to_ptr")
                        .expect("int_to_ptr");
                    let elem_ty: BasicTypeEnum<'ctx> = self.i64_type.into();
                    self.builder
                        .build_load(elem_ty, ptrv, "deref")
                        .expect("deref")
                } else {
                    panic!("deref: unsupported value kind");
                }
            }
            Expression::AddressOf(inner) => match &**inner {
                Expression::Ident(name) => {
                    if let Some(ptr) = self.locals.get(name) {
                        (*ptr).as_basic_value_enum()
                    } else {
                        panic!("unknown variable {}", name);
                    }
                }
                _ => unimplemented!("AddressOf supports idents only currently"),
            },
        }
    }
}

pub fn emit_llvm(prog: &Program) -> String {
    let context = Context::create();
    let mut cg = LLVMCodegen::new(&context, "amber_module");
    // テスト用 print 関数宣言（i64型を引数に取るvoid関数）
    let print_type = context
        .void_type()
        .fn_type(&[context.i64_type().into()], false);
    cg.module.add_function("print", print_type, None);

    // Declare libc `syscall` and define a small `amber_syscall` wrapper in the emitted
    // module so generated IR links without needing the Rust runtime. The wrapper simply
    // forwards all arguments to the system `syscall` function and returns its result.
    let i64t = context.i64_type();
    let syscall_type = i64t.fn_type(&[i64t.into(); 7], false);

    // Declare the external libc `syscall` (will be resolved by the system linker).
    let libc_syscall = cg.module.add_function("syscall", syscall_type, None);

    // Define `amber_syscall` in this module as a thin wrapper that forwards to `syscall`.
    let amber_fn = cg.module.add_function("amber_syscall", syscall_type, None);
    let entry_bb = context.append_basic_block(amber_fn, "entry");
    // Use a fresh builder for constructing the wrapper function body.
    let wrapper_builder = context.create_builder();
    wrapper_builder.position_at_end(entry_bb);

    // Collect the parameters of the amber wrapper and forward them to libc `syscall`.
    // build_call expects metadata values (BasicMetadataValueEnum), so collect those.
    let mut forward_args: Vec<inkwell::values::BasicMetadataValueEnum> = Vec::new();
    for i in 0..7 {
        let p = amber_fn.get_nth_param(i as u32).unwrap();
        // Optionally name the parameters for nicer IR
        p.set_name(&format!("a{}", i));
        // Convert the BasicValueEnum parameter into a BasicMetadataValueEnum
        forward_args.push(p.into());
    }

    let call = wrapper_builder
        .build_call(libc_syscall, &forward_args[..], "libc_syscall_call")
        .expect("libc syscall call");
    let ret = match call.try_as_basic_value().left() {
        Some(v) => v.into_int_value(),
        None => i64t.const_int(0, false),
    };
    let _ = wrapper_builder.build_return(Some(&ret));

    // Expose alloc_bytes so `alloc(type, n)` wrapper can call it; alloc_bytes(n) allocates n bytes.
    let i64ptr = i64t.ptr_type(inkwell::AddressSpace::from(0));
    let alloc_bytes_type = i64ptr.fn_type(&[i64t.into()], false);
    cg.module
        .add_function("alloc_bytes", alloc_bytes_type, None);

    // Note: `alloc` is implemented as a wrapper that calls `alloc_bytes(n * 8)` in codegen;
    // actual allocation is performed by alloc_bytes which we lower to mmap via amber_syscall.
    cg.compile_program(prog);
    cg.module.print_to_string().to_string()
}
