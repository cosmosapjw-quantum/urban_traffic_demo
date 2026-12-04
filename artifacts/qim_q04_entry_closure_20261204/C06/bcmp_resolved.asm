
/usr/lib/x86_64-linux-gnu/libc.so.6:     file format elf64-x86-64


Disassembly of section .text:

0000000000188620 <__nss_database_lookup@GLIBC_2.2.5+0x2e0>:
  188620:	f3 0f 1e fa          	endbr64
  188624:	48 83 fa 20          	cmp    $0x20,%rdx
  188628:	0f 82 d2 02 00 00    	jb     188900 <__nss_database_lookup@GLIBC_2.2.5+0x5c0>
  18862e:	c5 fe 6f 0e          	vmovdqu (%rsi),%ymm1
  188632:	c5 f5 74 0f          	vpcmpeqb (%rdi),%ymm1,%ymm1
  188636:	c5 fd d7 c1          	vpmovmskb %ymm1,%eax
  18863a:	ff c0                	inc    %eax
  18863c:	0f 85 be 00 00 00    	jne    188700 <__nss_database_lookup@GLIBC_2.2.5+0x3c0>
  188642:	48 83 fa 40          	cmp    $0x40,%rdx
  188646:	0f 86 38 02 00 00    	jbe    188884 <__nss_database_lookup@GLIBC_2.2.5+0x544>
  18864c:	c5 fe 6f 56 20       	vmovdqu 0x20(%rsi),%ymm2
  188651:	c5 ed 74 57 20       	vpcmpeqb 0x20(%rdi),%ymm2,%ymm2
  188656:	c5 fd d7 c2          	vpmovmskb %ymm2,%eax
  18865a:	ff c0                	inc    %eax
  18865c:	0f 85 be 00 00 00    	jne    188720 <__nss_database_lookup@GLIBC_2.2.5+0x3e0>
  188662:	48 81 fa 80 00 00 00 	cmp    $0x80,%rdx
  188669:	0f 86 01 02 00 00    	jbe    188870 <__nss_database_lookup@GLIBC_2.2.5+0x530>
  18866f:	c5 fe 6f 5e 40       	vmovdqu 0x40(%rsi),%ymm3
  188674:	c5 e5 74 5f 40       	vpcmpeqb 0x40(%rdi),%ymm3,%ymm3
  188679:	c5 fd d7 c3          	vpmovmskb %ymm3,%eax
  18867d:	ff c0                	inc    %eax
  18867f:	0f 85 bb 00 00 00    	jne    188740 <__nss_database_lookup@GLIBC_2.2.5+0x400>
  188685:	c5 fe 6f 66 60       	vmovdqu 0x60(%rsi),%ymm4
  18868a:	c5 dd 74 67 60       	vpcmpeqb 0x60(%rdi),%ymm4,%ymm4
  18868f:	c5 fd d7 cc          	vpmovmskb %ymm4,%ecx
  188693:	ff c1                	inc    %ecx
  188695:	0f 85 e0 00 00 00    	jne    18877b <__nss_database_lookup@GLIBC_2.2.5+0x43b>
  18869b:	48 81 fa 00 01 00 00 	cmp    $0x100,%rdx
  1886a2:	0f 87 e8 00 00 00    	ja     188790 <__nss_database_lookup@GLIBC_2.2.5+0x450>
  1886a8:	c5 fe 6f 4c 16 80    	vmovdqu -0x80(%rsi,%rdx,1),%ymm1
  1886ae:	c5 fe 6f 54 16 a0    	vmovdqu -0x60(%rsi,%rdx,1),%ymm2
  1886b4:	48 8d 7c 17 80       	lea    -0x80(%rdi,%rdx,1),%rdi
  1886b9:	48 8d 74 16 80       	lea    -0x80(%rsi,%rdx,1),%rsi
  1886be:	c5 f5 74 0f          	vpcmpeqb (%rdi),%ymm1,%ymm1
  1886c2:	c5 ed 74 57 20       	vpcmpeqb 0x20(%rdi),%ymm2,%ymm2
  1886c7:	c5 fe 6f 5e 40       	vmovdqu 0x40(%rsi),%ymm3
  1886cc:	c5 e5 74 5f 40       	vpcmpeqb 0x40(%rdi),%ymm3,%ymm3
  1886d1:	c5 fe 6f 66 60       	vmovdqu 0x60(%rsi),%ymm4
  1886d6:	c5 dd 74 67 60       	vpcmpeqb 0x60(%rdi),%ymm4,%ymm4
  1886db:	c5 ed db e9          	vpand  %ymm1,%ymm2,%ymm5
  1886df:	c5 dd db f3          	vpand  %ymm3,%ymm4,%ymm6
  1886e3:	c5 cd db fd          	vpand  %ymm5,%ymm6,%ymm7
  1886e7:	c5 fd d7 cf          	vpmovmskb %ymm7,%ecx
  1886eb:	ff c1                	inc    %ecx
  1886ed:	75 74                	jne    188763 <__nss_database_lookup@GLIBC_2.2.5+0x423>
  1886ef:	c5 f8 77             	vzeroupper
  1886f2:	c3                   	ret
  1886f3:	66 66 2e 0f 1f 84 00 	data16 cs nopw 0x0(%rax,%rax,1)
  1886fa:	00 00 00 00 
  1886fe:	66 90                	xchg   %ax,%ax
  188700:	f3 0f bc c0          	tzcnt  %eax,%eax
  188704:	0f b6 0c 06          	movzbl (%rsi,%rax,1),%ecx
  188708:	0f b6 04 07          	movzbl (%rdi,%rax,1),%eax
  18870c:	29 c8                	sub    %ecx,%eax
  18870e:	c5 f8 77             	vzeroupper
  188711:	c3                   	ret
  188712:	66 66 2e 0f 1f 84 00 	data16 cs nopw 0x0(%rax,%rax,1)
  188719:	00 00 00 00 
  18871d:	0f 1f 00             	nopl   (%rax)
  188720:	f3 0f bc c0          	tzcnt  %eax,%eax
  188724:	0f b6 4c 06 20       	movzbl 0x20(%rsi,%rax,1),%ecx
  188729:	0f b6 44 07 20       	movzbl 0x20(%rdi,%rax,1),%eax
  18872e:	29 c8                	sub    %ecx,%eax
  188730:	c5 f8 77             	vzeroupper
  188733:	c3                   	ret
  188734:	66 66 2e 0f 1f 84 00 	data16 cs nopw 0x0(%rax,%rax,1)
  18873b:	00 00 00 00 
  18873f:	90                   	nop
  188740:	f3 0f bc c0          	tzcnt  %eax,%eax
  188744:	0f b6 4c 06 40       	movzbl 0x40(%rsi,%rax,1),%ecx
  188749:	0f b6 44 07 40       	movzbl 0x40(%rdi,%rax,1),%eax
  18874e:	29 c8                	sub    %ecx,%eax
  188750:	c5 f8 77             	vzeroupper
  188753:	c3                   	ret
  188754:	66 66 2e 0f 1f 84 00 	data16 cs nopw 0x0(%rax,%rax,1)
  18875b:	00 00 00 00 
  18875f:	90                   	nop
