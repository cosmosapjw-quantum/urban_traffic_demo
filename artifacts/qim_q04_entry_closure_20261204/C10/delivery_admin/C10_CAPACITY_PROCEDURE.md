# C10 용량 판정: 전체 데이터 delta를 허용하는 유한 상한

이 문서는 실제 C09 source/raw 복원 완료 뒤 작성한 준비 절차다. C10 capacity helper는 아직 실행하지 않았다. AST parsing만 확인했으며 archive 생성, 복원, 삭제, Git mutation, 과학 실행은 하지 않았다. RAW/source에는 새 파일을 쓰지 않았다.

## 판단 경로

정밀 GNU snapshot parser와 changed-file 추정은 사용하지 않는다. C10 delta에 현재 세 root의 **모든 regular file**이 다시 들어간다고 가정한다. 따라서 mtime/ctime, 이름 변경, directory identity로 일부가 재수록되더라도 파일 payload 합계를 초과하지 않는다. 전체 dumpdir/header/긴 이름 metadata를 별도로 보수적으로 계상한다. 압축 이득과 sparse 절약은0이다.

C09 실제 full manifest는6,233 files /7,401,356,556 logical bytes다. 실제 archive는2,185,556,450 bytes이고, C09 source restore의 regular-file allocation은752,381,952 bytes였다. 이 archive 압축률을 C10에 적용하지 않는다. 마지막 공간 관측은18,256,535,552 bytes였으며, 공간은 예약되어 있지 않다. C10 직후 실제 측정이 최종 판단이다.

## 단 한 번의 실제 측정 명령

Root가 C10 source를 commit/push한 뒤, 모든 source/RAW 쓰기를 끝내고 실행한다. 미래 SHA를 미리 쓰지 않는다.

    python3 -B /home/cosmosapjw/research_backups/metroflow_q04_entry_closure_20261204/C10_capacity_preflight.py --c10-sha EXACT_PUSHED_C10_SHA

helper SHA256: ccb103079130159bee708d2ff61ab6642c02d990725894df02adab7ff93f55fa

출력은 외부 archive/C10_CAPACITY_CHECK.json이다. 기존 출력이 있으면 덮어쓰거나 재시도하지 않는다. 성공 exit0은 이 용량 계획의 충분조건만 뜻하고 Q04 과학 판정을 생성하지 않는다. 부족하면 실제 receipt를 보존한 채 exit2한다. 그 경우 압축률을 가정해서 진행하지 않는다.

## 실제 측정과 예산식

1. C10 HEAD/clean tree, 실제 C09 복원 receipts와 frozen manifest를 읽는다. 원래 collector를 읽기 전용으로 호출하고 C09 consumed map과 같은 record/authority/경로/크기/mode인지 확인한다. 역사적 expected SHA가 없는 입력은 실제 SHA를 읽는다. 기존182 external payload copy의 실제 bytes가 C09 map과 같은지 확인한다. 이 조건 아래 refresh 성공 시 새 external payload는 없고 INPUTS.C10.json만 추가된다. 새 map 예산은 C09 map 실제 크기+1MiB를4KiB로 올림한 값이다. 원래 refresh가 actual expected source SHA를 재검사하는 동작은 그대로다.
2. 실제 세 root 전체를 lstat으로 읽고 모든 regular file 크기를512B로 올린다. 각 현재 entry와 실제 삭제된 C09 entry당16KiB로 GNU header/longname/longlink/dumpdir/rename bookkeeping을 포함한다. relative path와 link target은1024bytes 이하인 현재 domain에서 계산한다. GNU sparse extent metadata도 sparse로 관측된 파일의 전체 logical size에서 보수적으로 추가하고 sparse payload 절약은 사용하지 않는다.
3. 이 tar 전체 데이터 상한에 설치된 zstd.h의 ZSTD_COMPRESSBOUND 정수식을 적용하고 CLI framing 여유8MiB를 더한다. 이것이 archive 예산이다. 현재 데이터의 실제 압축률은 사용하지 않는다.
4. 새 RAW restoration은 각 regular file의 실제 복원 filesystem block size(현재4KiB) 올림 합계+새map+directory/link당16KiB+filesystem metadata64MiB로 잡는다. C09 source/raw 복원사본은 삭제하지 않으며 이미 점유한 공간은 free-space 관측에 반영된다.
5. 새 source phase는 실제 C09 source restore의 전체 allocated bytes + C09 chain 밖 실제 신규 Git 객체 uncompressed bytes의4배 +1GiB pack/index 임시 여유 +64MiB metadata/log/ref 여유로 잡는다. 원래 protected bundle bytes는 보존되고 기존 세 layer는 새 bare repository에 실제 복원된다. 이 식은 현재 bounded source 변경과 기존 capture 명령의 운영 예산이며 임의의 다른 Git config나 동시 writer에 대한 정리는 아니다.
6. 새 live INPUTS.C10 map 예산을 다시 더하고 마지막1GiB를 가용 여유로 보유한다. 현재 f_bavail 공간이 위 추가 합계를 넘으면 실행 가능으로 기록한다. C09에서 검증된 모든 source/raw 사본과 archive layer를 유지한다.

C10 종료 뒤 발생하는 owned RAW 쓰기는 INPUTS.C10 map뿐이어야 한다. 다른 작업이 공간을 소비할 수 있으므로 root는 실제 capture 도중에도 free bytes를 관찰한다. 이 helper는 source/RAW를 변경하거나 backup/restore/native MetroFlow를 실행하지 않는다. 자신의 결과 JSON만 외부 archive에 독점 생성한다.

## 근거

GNU tar1.35 공식 release source https://ftp.gnu.org/gnu/tar/tar-1.35.tar.xz 를 메모리에서 읽었다. ReleaseSHA2564d62ff37342ec7aed748535323930c7cf94acf71c3591882b26a7ea50f3edc16, src/incremen.c SHA256fede03220e6f566a15fa83731abd731d4403a870dd8275e9638e6b62852069ff, src/create.c SHA256652c1666b33443e6ad5bd93594f1940a579e9c8d7dc14b44492f6fd59ef24a63. Source는 새·identity변경 directory와 mtime/ctime 기반 선택을 포함한다. 이 절차는 그 선택을 전부 무시하고 전체 데이터 상한을 써서 미선택에 따른 절약을 주장하지 않는다. 공식 manual: https://www.gnu.org/software/tar/manual/tar.html . 실제 zstd bound식은 /usr/include/zstd.h에서 읽었고 적용한 식과 추가 여유는 코드에 그대로 보인다.
