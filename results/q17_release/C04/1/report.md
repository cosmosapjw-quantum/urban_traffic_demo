# C04 1 PASS

실제 `Q09 26,400 s`에서 새 실행·캐시 적중·다른 경로 재내보내기 `30,297`행(`complete<=26400`: `1,671`, `exit`: `1,780`, SHA 앞 16자리 `f3852f1f646358c8`)의 바이트 일치를 확인했다. 격리 클론에서 `index.json` 내부 경로를 클론으로 갱신한 뒤 재봉인한 `entered=-1`(`ENTERED_NEGATIVE`)·`entered=NaN`(`TRIP_EVENT_MISSING`)은 모두 `rc=2`로 차단됐다. 외부 정적 기대표(`expected_static`) 없이 캐시 단독으로 `leg`를 알 수 없는 한계(`rc=0`)를 정직하게 기록했으며, `expected_static` 제공 시 `D05_N02`(`LEG_MISMATCH`)와 `D05_N07`(`INPUT_CHANGED`, `Barrier` TOCTOU)를 포함한 `d05_*` 9/9 및 `q16_c04` 3/3이 통과했다.

Q17-PARENTS C03@1@14f93ddbe64e48cca66259f3e6cc6856560821055f9103dedbaf6d4ea6fa4556
Q17-AUDIT 34e9dec19ae2f613d65ae45f1ef4736d4668c43ef30235ae440b6251bd030d3d
Q17-FILES baaf001b739bbdd185672061ba90c9762a078fb657b6c03abdea48deee8cd30c
