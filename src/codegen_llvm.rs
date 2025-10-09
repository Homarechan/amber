#![cfg(feature = "llvm")]

use crate::ast::*;
use inkwell::builder::Builder;
use inkwell::context::Context;
use inkwell::module::Module;
use inkwell::types::{BasicMetadataTypeEnum, BasicTypeEnum, IntType};
use inkwell::values::{BasicValue, BasicValueEnum, FunctionValue, PointerValue};
use inkwell::IntPredicate;
use std::collections::HashMap;

pub struct LLVMCodegen<'ctx> {
    pub context: &'ctx Context,
    pub module: Module<'ctx>,
    pub builder: Builder<'ctx>,
    pub i64_type: IntType<'ctx>,
    pub locals: HashMap<String, PointerValue<'ctx>>,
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
            string_globals: HashMap::new(),
        }
    }

    pub fn compile_program(&mut self, prog: &Program) {
        // declare functions first
        for f in &prog.functions {
            let param_types: Vec<BasicMetadataTypeEnum> =
                f.params.iter().map(|_| self.i64_type.into()).collect();
            let fn_type = self.i64_type.fn_type(&param_types[..], false);
            self.module.add_function(&f.name, fn_type, None);
        }

        // define functions
        for f in &prog.functions {
            self.compile_function(f);
        }
    }

    fn create_entry_alloca(&self, function: FunctionValue<'ctx>, name: &str) -> PointerValue<'ctx> {
        let entry = function
            .get_first_basic_block()
            .expect("function has entry");
        let builder = self.context.create_builder();
        match entry.get_first_instruction() {
            Some(instr) => builder.position_before(&instr),
            None => builder.position_at_end(entry),
        }
        builder.build_alloca(self.i64_type, name).expect("alloca")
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
            let alloca = self.create_entry_alloca(function, &p.name);
            let _ = self
                .builder
                .build_store(alloca, param)
                .expect("store param");
            self.locals.insert(p.name.clone(), alloca);
        }

        self.compile_block(&func.body, function);

        if function
            .get_last_basic_block()
            .and_then(|bb| bb.get_terminator())
            .is_none()
        {
            let zero = self.i64_type.const_int(0, false);
            let _ = self.builder.build_return(Some(&zero));
        }
    }

    fn compile_block(&mut self, block: &Block, function: FunctionValue<'ctx>) {
        for stmt in &block.statements {
            self.compile_statement(stmt, function);
        }
    }

    fn compile_statement(&mut self, stmt: &Statement, function: FunctionValue<'ctx>) {
        match stmt {
            Statement::VarDecl { ty: _, name, expr } => {
                let val = self.compile_expression(expr, function);
                let alloca = self.create_entry_alloca(function, name);
                let _ = self.builder.build_store(alloca, val);
                self.locals.insert(name.clone(), alloca);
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
                let cont_bb = self.context.append_basic_block(parent, "ifcont");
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

                self.builder.position_at_end(then_bb);
                self.compile_block(then_block, parent);
                if self
                    .builder
                    .get_insert_block()
                    .and_then(|b| b.get_terminator())
                    .is_none()
                {
                    let _ = self.builder.build_unconditional_branch(cont_bb);
                }

                self.builder.position_at_end(else_bb);
                if let Some(eb) = else_block {
                    self.compile_block(eb, parent);
                }
                if self
                    .builder
                    .get_insert_block()
                    .and_then(|b| b.get_terminator())
                    .is_none()
                {
                    let _ = self.builder.build_unconditional_branch(cont_bb);
                }

                self.builder.position_at_end(cont_bb);
            }
            Statement::For { .. } => {}
            Statement::Free(_) => {}
            Statement::Assign { .. } => {}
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
                // use context.const_string to create a const array (null-terminated)
                let const_arr = self.context.const_string(bytes, true);
                let arrt = const_arr.get_type();
                let gv = self.module.add_global(arrt, None, "str");
                gv.set_initializer(&const_arr);
                gv.set_constant(true);
                let ptr = gv.as_pointer_value();
                self.string_globals.insert(s.clone(), ptr);
                ptr.as_basic_value_enum()
            }
            Expression::Ident(name) => {
                if let Some(ptr) = self.locals.get(name) {
                    self.builder
                        .build_load(self.i64_type, *ptr, name)
                        .expect("load")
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
                    BinOp::Add => self
                        .builder
                        .build_int_add(l.into_int_value(), r.into_int_value(), "addtmp")
                        .expect("add")
                        .into(),
                    BinOp::Sub => self
                        .builder
                        .build_int_sub(l.into_int_value(), r.into_int_value(), "subtmp")
                        .expect("sub")
                        .into(),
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
                if func == "syscall" {
                    // syscall(number, arg1, arg2, arg3, arg4, arg5, arg6)
                    // Rust FFI: amber_syscall(num, a1, a2, a3, a4, a5, a6)
                    let mut compiled = Vec::new();
                    for a in args {
                        compiled.push(self.compile_expression(a, function));
                    }
                    // Fill missing args with 0
                    let mut args_meta = vec![self.i64_type.const_int(0, false).into(); 7];
                    for (i, v) in compiled.iter().enumerate().take(7) {
                        args_meta[i] = *v;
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
                self.builder
                    .build_load(self.i64_type, pv.into_pointer_value(), "deref")
                    .expect("deref")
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
    cg.compile_program(prog);
    cg.module.print_to_string().to_string()
}
