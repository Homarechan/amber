	.file	"amber_module"
	.text
	.globl	amber_syscall                   # -- Begin function amber_syscall
	.p2align	4
	.type	amber_syscall,@function
amber_syscall:                          # @amber_syscall
	.cfi_startproc
# %bb.0:                                # %entry
	pushq	%rax
	.cfi_def_cfa_offset 16
	movq	16(%rsp), %rax
	movq	%rax, (%rsp)
	callq	syscall@PLT
	popq	%rcx
	.cfi_def_cfa_offset 8
	retq
.Lfunc_end0:
	.size	amber_syscall, .Lfunc_end0-amber_syscall
	.cfi_endproc
                                        # -- End function
	.globl	vec_i64_new                     # -- Begin function vec_i64_new
	.p2align	4
	.type	vec_i64_new,@function
vec_i64_new:                            # @vec_i64_new
	.cfi_startproc
# %bb.0:                                # %entry
	subq	$24, %rsp
	.cfi_def_cfa_offset 32
	movq	%rdi, 8(%rsp)
	leaq	16(,%rdi,8), %rdx
	movq	$0, (%rsp)
	movl	$9, %edi
	movl	$3, %ecx
	movl	$34, %r8d
	xorl	%esi, %esi
	movq	$-1, %r9
	callq	amber_syscall@PLT
	movq	%rax, 16(%rsp)
	addq	$24, %rsp
	.cfi_def_cfa_offset 8
	retq
.Lfunc_end1:
	.size	vec_i64_new, .Lfunc_end1-vec_i64_new
	.cfi_endproc
                                        # -- End function
	.globl	vec_i64_len                     # -- Begin function vec_i64_len
	.p2align	4
	.type	vec_i64_len,@function
vec_i64_len:                            # @vec_i64_len
	.cfi_startproc
# %bb.0:                                # %entry
	movq	%rdi, -8(%rsp)
	movq	(%rdi), %rax
	retq
.Lfunc_end2:
	.size	vec_i64_len, .Lfunc_end2-vec_i64_len
	.cfi_endproc
                                        # -- End function
	.globl	vec_i64_cap                     # -- Begin function vec_i64_cap
	.p2align	4
	.type	vec_i64_cap,@function
vec_i64_cap:                            # @vec_i64_cap
	.cfi_startproc
# %bb.0:                                # %entry
	movq	%rdi, -8(%rsp)
	movq	8(%rdi), %rax
	retq
.Lfunc_end3:
	.size	vec_i64_cap, .Lfunc_end3-vec_i64_cap
	.cfi_endproc
                                        # -- End function
	.globl	vec_i64_push                    # -- Begin function vec_i64_push
	.p2align	4
	.type	vec_i64_push,@function
vec_i64_push:                           # @vec_i64_push
	.cfi_startproc
# %bb.0:                                # %entry
	movq	%rdi, -32(%rsp)
	movq	%rsi, -24(%rsp)
	movq	(%rdi), %rax
	movq	%rax, -16(%rsp)
	movq	8(%rdi), %rcx
	movq	%rcx, -8(%rsp)
	cmpq	%rcx, %rax
	movq	-32(%rsp), %rax
	retq
.Lfunc_end4:
	.size	vec_i64_push, .Lfunc_end4-vec_i64_push
	.cfi_endproc
                                        # -- End function
	.globl	vec_i64_get                     # -- Begin function vec_i64_get
	.p2align	4
	.type	vec_i64_get,@function
vec_i64_get:                            # @vec_i64_get
	.cfi_startproc
# %bb.0:                                # %entry
	movq	%rdi, -16(%rsp)
	movq	%rsi, -8(%rsp)
	movq	16(%rdi,%rsi,8), %rax
	retq
.Lfunc_end5:
	.size	vec_i64_get, .Lfunc_end5-vec_i64_get
	.cfi_endproc
                                        # -- End function
	.globl	vec_i64_set                     # -- Begin function vec_i64_set
	.p2align	4
	.type	vec_i64_set,@function
vec_i64_set:                            # @vec_i64_set
	.cfi_startproc
# %bb.0:                                # %entry
	movq	%rdi, -24(%rsp)
	movq	%rsi, -16(%rsp)
	movq	%rdx, -8(%rsp)
	retq
.Lfunc_end6:
	.size	vec_i64_set, .Lfunc_end6-vec_i64_set
	.cfi_endproc
                                        # -- End function
	.globl	vec_i64_free                    # -- Begin function vec_i64_free
	.p2align	4
	.type	vec_i64_free,@function
vec_i64_free:                           # @vec_i64_free
	.cfi_startproc
# %bb.0:                                # %entry
	subq	$24, %rsp
	.cfi_def_cfa_offset 32
	movq	%rdi, %rsi
	movq	%rdi, 8(%rsp)
	movq	8(%rdi), %rax
	movq	%rax, 16(%rsp)
	leaq	16(,%rax,8), %rdx
	movq	$0, (%rsp)
	movl	$11, %edi
	xorl	%ecx, %ecx
	xorl	%r8d, %r8d
	xorl	%r9d, %r9d
	callq	amber_syscall@PLT
	addq	$24, %rsp
	.cfi_def_cfa_offset 8
	retq
.Lfunc_end7:
	.size	vec_i64_free, .Lfunc_end7-vec_i64_free
	.cfi_endproc
                                        # -- End function
	.globl	main                            # -- Begin function main
	.p2align	4
	.type	main,@function
main:                                   # @main
	.cfi_startproc
# %bb.0:                                # %entry
	subq	$40, %rsp
	.cfi_def_cfa_offset 48
	movl	$4, %edi
	callq	vec_i64_new@PLT
	movq	%rax, (%rsp)
	movq	%rax, %rdi
	xorl	%esi, %esi
	callq	vec_i64_get@PLT
	movq	%rax, 8(%rsp)
	movq	(%rsp), %rdi
	movl	$1, %esi
	callq	vec_i64_get@PLT
	movq	%rax, 16(%rsp)
	movq	(%rsp), %rdi
	movl	$2, %esi
	callq	vec_i64_get@PLT
	movq	%rax, 24(%rsp)
	movq	8(%rsp), %rcx
	addq	16(%rsp), %rcx
	addq	%rax, %rcx
	movq	%rcx, 32(%rsp)
	movq	(%rsp), %rdi
	callq	vec_i64_free@PLT
	movq	8(%rsp), %rax
	addq	$40, %rsp
	.cfi_def_cfa_offset 8
	retq
.Lfunc_end8:
	.size	main, .Lfunc_end8-main
	.cfi_endproc
                                        # -- End function
	.section	".note.GNU-stack","",@progbits
