
target/release/metroflow-akm3-k06:     file format elf64-x86-64


Disassembly of section .text:

000000000010d170 <_RNvNtCsfQYdEWLBtgU_18metroflow_headless9k06_audit10avx2_batch>:
  10d170:	vmovdqu (%rdx),%ymm0
  10d174:	vpminsd 0x20(%rdx),%ymm0,%ymm0
  10d17a:	mov    (%rsi),%eax
  10d17c:	mov    0x4(%rsi),%ecx
  10d17f:	lea    (%rcx,%rax,1),%r8d
  10d183:	mov    0x8(%rsi),%esi
  10d186:	vpminsd 0x40(%rdx),%ymm0,%ymm0
  10d18c:	add    %esi,%r8d
  10d18f:	vpminsd 0x60(%rdx),%ymm0,%ymm0
  10d195:	vmovd  %eax,%xmm1
  10d199:	vpbroadcastd %xmm1,%ymm1
  10d19e:	vpminsd %ymm0,%ymm1,%ymm1
  10d1a3:	vpsubd %ymm1,%ymm0,%ymm2
  10d1a7:	vmovd  %ecx,%xmm3
  10d1ab:	vpbroadcastd %xmm3,%ymm3
  10d1b0:	vpminsd %ymm2,%ymm3,%ymm3
  10d1b5:	vpsubd %ymm3,%ymm2,%ymm2
  10d1b9:	vpaddd %ymm1,%ymm3,%ymm3
  10d1bd:	vmovd  %r8d,%xmm4
  10d1c2:	vpbroadcastd %xmm4,%ymm4
  10d1c7:	vpminsd %ymm4,%ymm0,%ymm4
  10d1cc:	vmovd  %esi,%xmm5
  10d1d0:	vpbroadcastd %xmm5,%ymm5
  10d1d5:	vpminsd %ymm2,%ymm5,%ymm2
  10d1da:	vpaddd %ymm3,%ymm2,%ymm2
  10d1de:	vmovdqu %ymm0,(%rdi)
  10d1e2:	vmovdqu %ymm4,0x20(%rdi)
  10d1e7:	vmovdqu %ymm1,0x40(%rdi)
  10d1ec:	vmovdqu %ymm3,0x60(%rdi)
  10d1f1:	vmovdqu %ymm2,0x80(%rdi)
  10d1f9:	vzeroupper
  10d1fc:	ret

Disassembly of section .init:

Disassembly of section .fini:

Disassembly of section .plt:
