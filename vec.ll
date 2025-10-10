; ModuleID = 'amber_module'
source_filename = "amber_module"

declare void @print(i64)

declare i64 @syscall(i64, i64, i64, i64, i64, i64, i64)

define i64 @amber_syscall(i64 %a0, i64 %a1, i64 %a2, i64 %a3, i64 %a4, i64 %a5, i64 %a6) {
entry:
  %libc_syscall_call = call i64 @syscall(i64 %a0, i64 %a1, i64 %a2, i64 %a3, i64 %a4, i64 %a5, i64 %a6)
  ret i64 %libc_syscall_call
}

declare ptr @alloc_bytes(i64)

define ptr @vec_i64_new(i64 %cap) {
entry:
  %p = alloca ptr, align 8
  %cap1 = alloca i64, align 8
  store i64 %cap, ptr %cap1, align 4
  %cap2 = load i64, ptr %cap1, align 4
  %addtmp = add i64 %cap2, 2
  %multmp = mul i64 %addtmp, 8
  %mmap_call = call i64 @amber_syscall(i64 9, i64 0, i64 %multmp, i64 3, i64 34, i64 -1, i64 0)
  %int_to_ptr = inttoptr i64 %mmap_call to ptr
  store ptr %int_to_ptr, ptr %p, align 8
  %p3 = load ptr, ptr %p, align 8
  ret ptr %p3
}

define i64 @vec_i64_len(ptr %v) {
entry:
  %v1 = alloca ptr, align 8
  store ptr %v, ptr %v1, align 8
  %v2 = load ptr, ptr %v1, align 8
  %ptr_add = getelementptr i64, ptr %v2, i64 0
  %deref = load i64, ptr %ptr_add, align 4
  ret i64 %deref
}

define i64 @vec_i64_cap(ptr %v) {
entry:
  %v1 = alloca ptr, align 8
  store ptr %v, ptr %v1, align 8
  %v2 = load ptr, ptr %v1, align 8
  %ptr_add = getelementptr i64, ptr %v2, i64 1
  %deref = load i64, ptr %ptr_add, align 4
  ret i64 %deref
}

define ptr @vec_i64_push(ptr %v, i64 %val) {
entry:
  %cap = alloca i64, align 8
  %len = alloca i64, align 8
  %val2 = alloca i64, align 8
  %v1 = alloca ptr, align 8
  store ptr %v, ptr %v1, align 8
  store i64 %val, ptr %val2, align 4
  %v3 = load ptr, ptr %v1, align 8
  %ptr_add = getelementptr i64, ptr %v3, i64 0
  %deref = load i64, ptr %ptr_add, align 4
  store i64 %deref, ptr %len, align 4
  %v4 = load ptr, ptr %v1, align 8
  %ptr_add5 = getelementptr i64, ptr %v4, i64 1
  %deref6 = load i64, ptr %ptr_add5, align 4
  store i64 %deref6, ptr %cap, align 4
  %len7 = load i64, ptr %len, align 4
  %cap8 = load i64, ptr %cap, align 4
  %lttmp = icmp slt i64 %len7, %cap8
  %booltoint = zext i1 %lttmp to i64
  %ifcond = icmp ne i64 %booltoint, 0
  br i1 %ifcond, label %then, label %else

then:                                             ; preds = %entry
  %v9 = load ptr, ptr %v1, align 8
  ret ptr %v9

else:                                             ; preds = %entry
  %v10 = load ptr, ptr %v1, align 8
  ret ptr %v10
}

define i64 @vec_i64_get(ptr %v, i64 %idx) {
entry:
  %idx2 = alloca i64, align 8
  %v1 = alloca ptr, align 8
  store ptr %v, ptr %v1, align 8
  store i64 %idx, ptr %idx2, align 4
  %v3 = load ptr, ptr %v1, align 8
  %ptr_add = getelementptr i64, ptr %v3, i64 2
  %idx4 = load i64, ptr %idx2, align 4
  %ptr_add5 = getelementptr i64, ptr %ptr_add, i64 %idx4
  %deref = load i64, ptr %ptr_add5, align 4
  ret i64 %deref
}

define void @vec_i64_set(ptr %v, i64 %idx, i64 %val) {
entry:
  %val3 = alloca i64, align 8
  %idx2 = alloca i64, align 8
  %v1 = alloca ptr, align 8
  store ptr %v, ptr %v1, align 8
  store i64 %idx, ptr %idx2, align 4
  store i64 %val, ptr %val3, align 4
  ret void
}

define void @vec_i64_free(ptr %v) {
entry:
  %cap = alloca i64, align 8
  %v1 = alloca ptr, align 8
  store ptr %v, ptr %v1, align 8
  %v2 = load ptr, ptr %v1, align 8
  %ptr_add = getelementptr i64, ptr %v2, i64 1
  %deref = load i64, ptr %ptr_add, align 4
  store i64 %deref, ptr %cap, align 4
  %v3 = load ptr, ptr %v1, align 8
  %cap4 = load i64, ptr %cap, align 4
  %addtmp = add i64 %cap4, 2
  %multmp = mul i64 %addtmp, 8
  %munmap_call = call i64 @amber_syscall(i64 11, ptr %v3, i64 %multmp, i64 0, i64 0, i64 0, i64 0)
  ret void
}

define i64 @main() {
entry:
  %sum = alloca i64, align 8
  %c = alloca i64, align 8
  %b = alloca i64, align 8
  %a = alloca i64, align 8
  %v = alloca ptr, align 8
  %calltmp = call ptr @vec_i64_new(i64 4)
  store ptr %calltmp, ptr %v, align 8
  %v1 = load ptr, ptr %v, align 8
  %calltmp2 = call i64 @vec_i64_get(ptr %v1, i64 0)
  store i64 %calltmp2, ptr %a, align 4
  %v3 = load ptr, ptr %v, align 8
  %calltmp4 = call i64 @vec_i64_get(ptr %v3, i64 1)
  store i64 %calltmp4, ptr %b, align 4
  %v5 = load ptr, ptr %v, align 8
  %calltmp6 = call i64 @vec_i64_get(ptr %v5, i64 2)
  store i64 %calltmp6, ptr %c, align 4
  %a7 = load i64, ptr %a, align 4
  %b8 = load i64, ptr %b, align 4
  %addtmp = add i64 %a7, %b8
  %c9 = load i64, ptr %c, align 4
  %addtmp10 = add i64 %addtmp, %c9
  store i64 %addtmp10, ptr %sum, align 4
  %v11 = load ptr, ptr %v, align 8
  call void @vec_i64_free(ptr %v11)
  %a12 = load i64, ptr %a, align 4
  ret i64 %a12
}
