; ModuleID = 'amber_module'
source_filename = "amber_module"

declare void @print(i64)

declare i64 @amber_syscall(i64, i64, i64, i64, i64, i64, i64)

declare ptr @alloc_bytes(i64)

define i64 @print_(i64 %x) {
entry:
  %x1 = alloca i64, align 8
  store i64 %x, ptr %x1, align 4
  %x2 = load i64, ptr %x1, align 4
  %syscall_call = call i64 @amber_syscall(i64 1, i64 %x2, i64 8, i64 0, i64 0, i64 0, i64 0)
  ret i64 0
}

define i64 @main() {
entry:
  %pid = alloca i64, align 8
  %syscall_call = call i64 @amber_syscall(i64 39, i64 0, i64 0, i64 0, i64 0, i64 0, i64 0)
  store i64 %syscall_call, ptr %pid, align 4
  %pid1 = load i64, ptr %pid, align 4
  call void @print_(i64 %pid1)
  %syscall_call2 = call i64 @amber_syscall(i64 60, i64 0, i64 0, i64 0, i64 0, i64 0, i64 0)
  ret i64 0
}
