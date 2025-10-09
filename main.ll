; ModuleID = 'amber_module'
source_filename = "amber_module"

@str = constant [6 x i8] c"hello\00"

declare void @print(i64)

define i64 @main() {
entry:
  %z = alloca i64, align 8
  %y = alloca i64, align 8
  %x = alloca i64, align 8
  store i64 5, ptr %x, align 4
  store ptr @str, ptr %y, align 8
  %y1 = load i64, ptr %y, align 4
  store i64 %y1, ptr %z, align 4
  %y2 = load i64, ptr %y, align 4
  ret i64 %y2
}
