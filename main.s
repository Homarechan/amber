	.file	"amber_module"
	.text
	.globl	main                            # -- Begin function main
	.p2align	4
	.type	main,@function
main:                                   # @main
	.cfi_startproc
# %bb.0:                                # %entry
	movq	$5, -24(%rsp)
	movq	str@GOTPCREL(%rip), %rax
	movq	%rax, -16(%rsp)
	movq	%rax, -8(%rsp)
	retq
.Lfunc_end0:
	.size	main, .Lfunc_end0-main
	.cfi_endproc
                                        # -- End function
	.type	str,@object                     # @str
	.section	.rodata,"a",@progbits
	.globl	str
str:
	.asciz	"hello"
	.size	str, 6

	.section	".note.GNU-stack","",@progbits
