0000000000064420 <metroflow_headless::akm4_footprint::midpoint::add_stage_avx2>:
   64420:	c4 e2 7d 19 c0       	vbroadcastsd %xmm0,%ymm0
   64425:	c5 fd 59 0a          	vmulpd (%rdx),%ymm0,%ymm1
   64429:	c5 f5 58 0e          	vaddpd (%rsi),%ymm1,%ymm1
   6442d:	c5 fd 59 52 20       	vmulpd 0x20(%rdx),%ymm0,%ymm2
   64432:	c5 ed 58 56 20       	vaddpd 0x20(%rsi),%ymm2,%ymm2
   64437:	c5 fd 59 5a 40       	vmulpd 0x40(%rdx),%ymm0,%ymm3
   6443c:	c5 e5 58 5e 40       	vaddpd 0x40(%rsi),%ymm3,%ymm3
   64441:	c5 fd 59 42 60       	vmulpd 0x60(%rdx),%ymm0,%ymm0
   64446:	c5 fd 58 46 60       	vaddpd 0x60(%rsi),%ymm0,%ymm0
   6444b:	c5 fd 11 0f          	vmovupd %ymm1,(%rdi)
   6444f:	c5 fd 11 57 20       	vmovupd %ymm2,0x20(%rdi)
   64454:	c5 fd 11 5f 40       	vmovupd %ymm3,0x40(%rdi)
   64459:	c5 fd 11 47 60       	vmovupd %ymm0,0x60(%rdi)
   6445e:	c5 f8 77             	vzeroupper
   64461:	c3                   	ret
   64462:	cc                   	int3
   64463:	cc                   	int3
   64464:	cc                   	int3
   64465:	cc                   	int3
   64466:	cc                   	int3
   64467:	cc                   	int3
   64468:	cc                   	int3
   64469:	cc                   	int3
   6446a:	cc                   	int3
   6446b:	cc                   	int3
   6446c:	cc                   	int3
   6446d:	cc                   	int3
   6446e:	cc                   	int3
   6446f:	cc                   	int3
