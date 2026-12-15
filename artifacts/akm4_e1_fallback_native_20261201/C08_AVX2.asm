000000000012f6f0 <metroflow_headless::k06_receipt_audit::product_avx2>:
  12f6f0:	c4 e2 7d 35 02       	vpmovzxdq (%rdx),%ymm0
  12f6f5:	c5 f9 6e ce          	vmovd  %esi,%xmm1
  12f6f9:	c4 e2 7d 58 c9       	vpbroadcastd %xmm1,%ymm1
  12f6fe:	c5 f5 f4 c0          	vpmuludq %ymm0,%ymm1,%ymm0
  12f702:	c5 fe 7f 07          	vmovdqu %ymm0,(%rdi)
  12f706:	c5 f8 77             	vzeroupper
  12f709:	c3                   	ret
  12f70a:	cc                   	int3
  12f70b:	cc                   	int3
  12f70c:	cc                   	int3
  12f70d:	cc                   	int3
  12f70e:	cc                   	int3
  12f70f:	cc                   	int3
