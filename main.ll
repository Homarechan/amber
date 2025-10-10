; ModuleID = 'amber_module'
source_filename = "amber_module"

declare void @print(i64)

declare i64 @amber_syscall(i64, i64, i64, i64, i64, i64, i64)

declare ptr @alloc_bytes(i64)

define i64 @main() {
entry:
  %x = alloca i64, align 8
  store i64 9, ptr %x, align 4
  %x1 = load i64, ptr %x, align 4
  ret i64 %x1
}
