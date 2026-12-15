
/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/bin_c05/metroflow-qim-run:     file format elf64-x86-64


Disassembly of section .text:

00000000001468e0 <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>>:
  1468e0:	55                   	push   %rbp
  1468e1:	41 57                	push   %r15
  1468e3:	41 56                	push   %r14
  1468e5:	41 55                	push   %r13
  1468e7:	41 54                	push   %r12
  1468e9:	53                   	push   %rbx
  1468ea:	48 83 ec 68          	sub    $0x68,%rsp
  1468ee:	48 89 cd             	mov    %rcx,%rbp
  1468f1:	49 89 d5             	mov    %rdx,%r13
  1468f4:	49 89 f7             	mov    %rsi,%r15
  1468f7:	48 89 fb             	mov    %rdi,%rbx
  1468fa:	66 66 66 64 48 8b 04 	data16 data16 data16 mov %fs:0x0,%rax
  146901:	25 00 00 00 00 
  146906:	4c 8d a0 70 ff ff ff 	lea    -0x90(%rax),%r12
  14690d:	80 b8 98 ff ff ff 01 	cmpb   $0x1,-0x68(%rax)
  146914:	4d 89 e6             	mov    %r12,%r14
  146917:	0f 85 ac 02 00 00    	jne    146bc9 <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x2e9>
  14691d:	49 83 3e 00          	cmpq   $0x0,(%r14)
  146921:	0f 85 08 01 00 00    	jne    146a2f <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x14f>
  146927:	49 c7 06 ff ff ff ff 	movq   $0xffffffffffffffff,(%r14)
  14692e:	49 8d 7e 08          	lea    0x8(%r14),%rdi
  146932:	e8 c9 8f 01 00       	call   15f900 <<_metroflow_rust::v1_road::v1_qim_road::traversal_cache::Cache>::initialize>
  146937:	84 c0                	test   %al,%al
  146939:	0f 84 ed 00 00 00    	je     146a2c <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x14c>
  14693f:	48 b8 15 7c 4a 7f b9 	movabs $0x9e3779b97f4a7c15,%rax
  146946:	79 37 9e 
  146949:	49 33 07             	xor    (%r15),%rax
  14694c:	48 b9 b9 e5 e4 1c 6d 	movabs $0xbf58476d1ce4e5b9,%rcx
  146953:	47 58 bf 
  146956:	48 0f af c1          	imul   %rcx,%rax
  14695a:	48 c1 c0 1b          	rol    $0x1b,%rax
  14695e:	49 33 47 08          	xor    0x8(%r15),%rax
  146962:	48 0f af c1          	imul   %rcx,%rax
  146966:	48 c1 c0 1b          	rol    $0x1b,%rax
  14696a:	49 33 47 10          	xor    0x10(%r15),%rax
  14696e:	48 0f af c1          	imul   %rcx,%rax
  146972:	48 c1 c0 1b          	rol    $0x1b,%rax
  146976:	49 33 47 18          	xor    0x18(%r15),%rax
  14697a:	48 0f af c1          	imul   %rcx,%rax
  14697e:	48 c1 c0 1b          	rol    $0x1b,%rax
  146982:	49 33 47 20          	xor    0x20(%r15),%rax
  146986:	48 0f af c1          	imul   %rcx,%rax
  14698a:	48 c1 c0 1b          	rol    $0x1b,%rax
  14698e:	49 33 47 28          	xor    0x28(%r15),%rax
  146992:	48 0f af c1          	imul   %rcx,%rax
  146996:	48 c1 c0 1b          	rol    $0x1b,%rax
  14699a:	48 89 c2             	mov    %rax,%rdx
  14699d:	48 c1 ea 1e          	shr    $0x1e,%rdx
  1469a1:	48 31 c2             	xor    %rax,%rdx
  1469a4:	48 0f af d1          	imul   %rcx,%rdx
  1469a8:	48 89 d0             	mov    %rdx,%rax
  1469ab:	48 c1 e8 1b          	shr    $0x1b,%rax
  1469af:	48 31 d0             	xor    %rdx,%rax
  1469b2:	48 b9 eb 11 31 13 bb 	movabs $0x94d049bb133111eb,%rcx
  1469b9:	49 d0 94 
  1469bc:	48 0f af c8          	imul   %rax,%rcx
  1469c0:	48 89 cf             	mov    %rcx,%rdi
  1469c3:	48 c1 ef 1f          	shr    $0x1f,%rdi
  1469c7:	31 cf                	xor    %ecx,%edi
  1469c9:	81 e7 ff 0f 00 00    	and    $0xfff,%edi
  1469cf:	49 8b 76 18          	mov    0x18(%r14),%rsi
  1469d3:	48 39 f7             	cmp    %rsi,%rdi
  1469d6:	0f 83 2c 02 00 00    	jae    146c08 <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x328>
  1469dc:	49 8b 46 10          	mov    0x10(%r14),%rax
  1469e0:	c1 e7 06             	shl    $0x6,%edi
  1469e3:	0f 10 04 38          	movups (%rax,%rdi,1),%xmm0
  1469e7:	0f 10 4c 38 10       	movups 0x10(%rax,%rdi,1),%xmm1
  1469ec:	0f 10 54 38 20       	movups 0x20(%rax,%rdi,1),%xmm2
  1469f1:	0f 10 5c 38 30       	movups 0x30(%rax,%rdi,1),%xmm3
  1469f6:	0f 29 5c 24 50       	movaps %xmm3,0x50(%rsp)
  1469fb:	0f 29 54 24 40       	movaps %xmm2,0x40(%rsp)
  146a00:	0f 29 4c 24 30       	movaps %xmm1,0x30(%rsp)
  146a05:	0f 29 44 24 20       	movaps %xmm0,0x20(%rsp)
  146a0a:	80 7c 24 58 00       	cmpb   $0x0,0x58(%rsp)
  146a0f:	74 1b                	je     146a2c <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x14c>
  146a11:	48 8d 7c 24 20       	lea    0x20(%rsp),%rdi
  146a16:	ba 30 00 00 00       	mov    $0x30,%edx
  146a1b:	4c 89 fe             	mov    %r15,%rsi
  146a1e:	ff 15 5c 32 1e 00    	call   *0x1e325c(%rip)        # 329c80 <bcmp@GLIBC_2.2.5>
  146a24:	85 c0                	test   %eax,%eax
  146a26:	0f 84 8f 01 00 00    	je     146bbb <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x2db>
  146a2c:	49 ff 06             	incq   (%r14)
  146a2f:	f2 0f 10 45 00       	movsd  0x0(%rbp),%xmm0
  146a34:	48 8d 7c 24 20       	lea    0x20(%rsp),%rdi
  146a39:	4c 89 ee             	mov    %r13,%rsi
  146a3c:	e8 ff 32 14 00       	call   289d40 <<_metroflow_rust::v1_road::Motion>::passage>
  146a41:	48 8b 44 24 20       	mov    0x20(%rsp),%rax
  146a46:	f2 0f 10 4c 24 28    	movsd  0x28(%rsp),%xmm1
  146a4c:	48 83 f8 ff          	cmp    $0xffffffffffffffff,%rax
  146a50:	74 16                	je     146a68 <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x188>
  146a52:	0f 10 44 24 30       	movups 0x30(%rsp),%xmm0
  146a57:	0f 11 43 10          	movups %xmm0,0x10(%rbx)
  146a5b:	48 89 03             	mov    %rax,(%rbx)
  146a5e:	f2 0f 11 4b 08       	movsd  %xmm1,0x8(%rbx)
  146a63:	e9 41 01 00 00       	jmp    146ba9 <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x2c9>
  146a68:	41 80 7c 24 28 01    	cmpb   $0x1,0x28(%r12)
  146a6e:	0f 85 70 01 00 00    	jne    146be4 <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x304>
  146a74:	4d 89 e6             	mov    %r12,%r14
  146a77:	49 83 3e 00          	cmpq   $0x0,(%r14)
  146a7b:	0f 85 1c 01 00 00    	jne    146b9d <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x2bd>
  146a81:	49 c7 06 ff ff ff ff 	movq   $0xffffffffffffffff,(%r14)
  146a88:	49 8d 7e 08          	lea    0x8(%r14),%rdi
  146a8c:	4d 8b 2f             	mov    (%r15),%r13
  146a8f:	49 8b 6f 08          	mov    0x8(%r15),%rbp
  146a93:	4d 8b 67 10          	mov    0x10(%r15),%r12
  146a97:	49 8b 47 18          	mov    0x18(%r15),%rax
  146a9b:	48 89 44 24 18       	mov    %rax,0x18(%rsp)
  146aa0:	49 8b 47 20          	mov    0x20(%r15),%rax
  146aa4:	48 89 44 24 10       	mov    %rax,0x10(%rsp)
  146aa9:	4d 8b 7f 28          	mov    0x28(%r15),%r15
  146aad:	f2 0f 11 4c 24 08    	movsd  %xmm1,0x8(%rsp)
  146ab3:	e8 48 8e 01 00       	call   15f900 <<_metroflow_rust::v1_road::v1_qim_road::traversal_cache::Cache>::initialize>
  146ab8:	f2 0f 10 4c 24 08    	movsd  0x8(%rsp),%xmm1
  146abe:	84 c0                	test   %al,%al
  146ac0:	0f 84 d4 00 00 00    	je     146b9a <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x2ba>
  146ac6:	48 b8 15 7c 4a 7f b9 	movabs $0x9e3779b97f4a7c15,%rax
  146acd:	79 37 9e 
  146ad0:	4c 31 e8             	xor    %r13,%rax
  146ad3:	48 b9 b9 e5 e4 1c 6d 	movabs $0xbf58476d1ce4e5b9,%rcx
  146ada:	47 58 bf 
  146add:	48 0f af c1          	imul   %rcx,%rax
  146ae1:	48 c1 c0 1b          	rol    $0x1b,%rax
  146ae5:	48 31 e8             	xor    %rbp,%rax
  146ae8:	48 0f af c1          	imul   %rcx,%rax
  146aec:	48 c1 c0 1b          	rol    $0x1b,%rax
  146af0:	4d 89 e3             	mov    %r12,%r11
  146af3:	4c 31 e0             	xor    %r12,%rax
  146af6:	48 0f af c1          	imul   %rcx,%rax
  146afa:	48 c1 c0 1b          	rol    $0x1b,%rax
  146afe:	4c 8b 44 24 18       	mov    0x18(%rsp),%r8
  146b03:	4c 31 c0             	xor    %r8,%rax
  146b06:	48 0f af c1          	imul   %rcx,%rax
  146b0a:	48 c1 c0 1b          	rol    $0x1b,%rax
  146b0e:	4c 8b 64 24 10       	mov    0x10(%rsp),%r12
  146b13:	4c 31 e0             	xor    %r12,%rax
  146b16:	48 0f af c1          	imul   %rcx,%rax
  146b1a:	48 c1 c0 1b          	rol    $0x1b,%rax
  146b1e:	4c 31 f8             	xor    %r15,%rax
  146b21:	48 0f af c1          	imul   %rcx,%rax
  146b25:	48 c1 c0 1b          	rol    $0x1b,%rax
  146b29:	48 89 c2             	mov    %rax,%rdx
  146b2c:	48 c1 ea 1e          	shr    $0x1e,%rdx
  146b30:	48 31 c2             	xor    %rax,%rdx
  146b33:	48 0f af d1          	imul   %rcx,%rdx
  146b37:	48 89 d0             	mov    %rdx,%rax
  146b3a:	48 c1 e8 1b          	shr    $0x1b,%rax
  146b3e:	48 31 d0             	xor    %rdx,%rax
  146b41:	48 b9 eb 11 31 13 bb 	movabs $0x94d049bb133111eb,%rcx
  146b48:	49 d0 94 
  146b4b:	48 0f af c8          	imul   %rax,%rcx
  146b4f:	48 89 cf             	mov    %rcx,%rdi
  146b52:	48 c1 ef 1f          	shr    $0x1f,%rdi
  146b56:	31 cf                	xor    %ecx,%edi
  146b58:	81 e7 ff 0f 00 00    	and    $0xfff,%edi
  146b5e:	49 8b 76 18          	mov    0x18(%r14),%rsi
  146b62:	48 39 f7             	cmp    %rsi,%rdi
  146b65:	0f 83 ac 00 00 00    	jae    146c17 <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x337>
  146b6b:	49 8b 46 10          	mov    0x10(%r14),%rax
  146b6f:	c1 e7 06             	shl    $0x6,%edi
  146b72:	4c 89 2c 38          	mov    %r13,(%rax,%rdi,1)
  146b76:	48 89 6c 38 08       	mov    %rbp,0x8(%rax,%rdi,1)
  146b7b:	4c 89 5c 38 10       	mov    %r11,0x10(%rax,%rdi,1)
  146b80:	4c 89 44 38 18       	mov    %r8,0x18(%rax,%rdi,1)
  146b85:	4c 89 64 38 20       	mov    %r12,0x20(%rax,%rdi,1)
  146b8a:	4c 89 7c 38 28       	mov    %r15,0x28(%rax,%rdi,1)
  146b8f:	f2 0f 11 4c 38 30    	movsd  %xmm1,0x30(%rax,%rdi,1)
  146b95:	c6 44 38 38 01       	movb   $0x1,0x38(%rax,%rdi,1)
  146b9a:	49 ff 06             	incq   (%r14)
  146b9d:	f2 0f 11 4b 08       	movsd  %xmm1,0x8(%rbx)
  146ba2:	48 c7 03 ff ff ff ff 	movq   $0xffffffffffffffff,(%rbx)
  146ba9:	48 89 d8             	mov    %rbx,%rax
  146bac:	48 83 c4 68          	add    $0x68,%rsp
  146bb0:	5b                   	pop    %rbx
  146bb1:	41 5c                	pop    %r12
  146bb3:	41 5d                	pop    %r13
  146bb5:	41 5e                	pop    %r14
  146bb7:	41 5f                	pop    %r15
  146bb9:	5d                   	pop    %rbp
  146bba:	c3                   	ret
  146bbb:	48 8b 44 24 50       	mov    0x50(%rsp),%rax
  146bc0:	49 ff 06             	incq   (%r14)
  146bc3:	48 89 43 08          	mov    %rax,0x8(%rbx)
  146bc7:	eb d9                	jmp    146ba2 <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x2c2>
  146bc9:	4c 89 e7             	mov    %r12,%rdi
  146bcc:	31 f6                	xor    %esi,%esi
  146bce:	e8 1d 4b 0e 00       	call   22b6f0 <<std::sys::thread_local::native::lazy::Storage<core::cell::RefCell<_metroflow_rust::v1_road::v1_qim_road::traversal_cache::Cache>, ()>>::get_or_init_slow::<_metroflow_rust::v1_road::v1_qim_road::traversal_cache::TABLE::__rust_std_internal_init_fn>>
  146bd3:	49 89 c6             	mov    %rax,%r14
  146bd6:	48 85 c0             	test   %rax,%rax
  146bd9:	0f 85 3e fd ff ff    	jne    14691d <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x3d>
  146bdf:	e9 4b fe ff ff       	jmp    146a2f <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x14f>
  146be4:	4c 89 e7             	mov    %r12,%rdi
  146be7:	31 f6                	xor    %esi,%esi
  146be9:	f2 0f 11 4c 24 08    	movsd  %xmm1,0x8(%rsp)
  146bef:	e8 fc 4a 0e 00       	call   22b6f0 <<std::sys::thread_local::native::lazy::Storage<core::cell::RefCell<_metroflow_rust::v1_road::v1_qim_road::traversal_cache::Cache>, ()>>::get_or_init_slow::<_metroflow_rust::v1_road::v1_qim_road::traversal_cache::TABLE::__rust_std_internal_init_fn>>
  146bf4:	f2 0f 10 4c 24 08    	movsd  0x8(%rsp),%xmm1
  146bfa:	49 89 c6             	mov    %rax,%r14
  146bfd:	48 85 c0             	test   %rax,%rax
  146c00:	0f 85 71 fe ff ff    	jne    146a77 <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x197>
  146c06:	eb 95                	jmp    146b9d <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x2bd>
  146c08:	48 8d 15 f1 83 1d 00 	lea    0x1d83f1(%rip),%rdx        # 31f000 <anon.4bd234d9a941cfa31d95b8a7b57aa902.113.llvm.16641299323939542692+0x180>
  146c0f:	ff 15 5b 31 1e 00    	call   *0x1e315b(%rip)        # 329d70 <_DYNAMIC+0x3f8>
  146c15:	eb 0d                	jmp    146c24 <_metroflow_rust::v1_road::v1_qim_road::traversal_cache::exact::<_metroflow_rust::core_error::CoreError, <_metroflow_rust::v1_road::V1Road>::qim_traversal::{closure#0}>+0x344>
  146c17:	48 8d 15 fa 83 1d 00 	lea    0x1d83fa(%rip),%rdx        # 31f018 <anon.4bd234d9a941cfa31d95b8a7b57aa902.113.llvm.16641299323939542692+0x198>
  146c1e:	ff 15 4c 31 1e 00    	call   *0x1e314c(%rip)        # 329d70 <_DYNAMIC+0x3f8>
  146c24:	0f 0b                	ud2
  146c26:	49 ff 06             	incq   (%r14)
  146c29:	48 89 c7             	mov    %rax,%rdi
  146c2c:	e8 cf 60 1d 00       	call   31cd00 <_Unwind_Resume@plt>
  146c31:	49 ff 06             	incq   (%r14)
  146c34:	48 89 c7             	mov    %rax,%rdi
  146c37:	e8 c4 60 1d 00       	call   31cd00 <_Unwind_Resume@plt>
  146c3c:	cc                   	int3
  146c3d:	cc                   	int3
  146c3e:	cc                   	int3
  146c3f:	cc                   	int3
