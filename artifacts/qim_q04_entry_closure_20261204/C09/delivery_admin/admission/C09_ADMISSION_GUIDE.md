# C09 과학적 PLAN admission helper — 준비본

이 helper는 실제 양성 native SCIENTIFIC_GATE와 root의 aggregate adverse controls가 모두 끝난 뒤 root가 검토하여 한 번 실행한다. 현재는 준비본이며 과학적 승인, source 변경, 빌드, native/frontend 검증을 실행하지 않았다. 원래 C07 과학 소비자가 과학 판정의 권위다. 이 Python helper는 정확한 결과 bytes의 전달, 허용된 source/PLAN 문서 변경, 실제 Rust build 및 native CLI 호출의 행정 절차만 수행한다.

## 고정 입력

- Repo: /home/cosmosapjw/metroflow_q04_entry_closure_20261204
- RAW: /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204
- TARGET: /home/cosmosapjw/metroflow_q04_native_economy_target_20261204
- 실제 SCI: RAW/completion_v2/SCIENTIFIC_GATE.json
- 원래 PLAN1.2: artifacts/qim_q04_entry_closure_20261204/C09/PLAN_1_2.json
- helper SHA256: aaae6eacdf745cb588b4371a7c499fb94cab2b9decc2e98049aa4d3019f10e8e
- C09_REVIEWED_INPUTS.json SHA256: fc2a2eed24191268e696e37507711e3826c40702464be923c48ea1f6e5034028

root가 실제 SCI의 정확한 SHA를 제공해야 한다. helper는 검토된 48개 파일, control Rust 파일 집합, 16개 현재 없는 config 경로를 확인한다. SCI의 exact C05/C07/contract/source identity, 13개 positive gate와 8개 component 해시는 전달의 사전 조건이다. 이 header 검사가 과학적 계산의 대체물은 아니다. 과학적 결과를 생성·수정하거나 미실행을 성공으로 만들지 않는다.

현재 RESULTS_KO.draft.md SHA256 7557e89d18d2091ae3ed857dac5f81c16b804d34d76b767c3ec05242a40fc648를 보호하고 수정하지 않는다. 보존된 PLAN1.2/SSOT1.2/Q03 source snapshot과 historical 실패 자료도 수정하지 않는다.

## 실제 실행 전 조건

actual SCI 생성과 root의 adversarial controls 완료 후에만 아래 명령을 사용한다. 두 인자는 미리 확인한 정확한 SHA다. helper는 성공/실패 output이 이미 있거나 current source가 달라지면 덮어쓰거나 재시도하지 않는다. 실패 뒤에는 원본과 중간 결과를 남기며 자동 rollback, cleanup 또는 retry가 없다. root가 원인을 읽고 다음 조치를 별도로 결정해야 한다.

    python3 -B /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/C09_publication/c09_admit.py \
      --scientific-sha "$q04_actual_scientific_sha" \
      --reviewed-inputs-sha fc2a2eed24191268e696e37507711e3826c40702464be923c48ea1f6e5034028

q04_actual_scientific_sha는 root가 실제 native 결과와 대조하여 정한 64자리 SHA다. 가짜 값, placeholder 또는 helper가 만들어낸 판정으로 대체하지 않는다. 실행 전후 결과는 다음 고정 경로로 남는다.

| 산출물 | 경로 |
|---|---|
| SCI와 정확한 여덟 component bytes | REPO/artifacts/qim_q04_entry_closure_20261204/C09/completion/ |
| 한 번의 실제 시도, 원본·변경·build·compiler·CLI 로그 | RAW/C09_plan_admission/final_run/ |
| 고정 native control binary와 lock | RAW/bin_c09_plan_final/metroflow, binary_lock.json |
| 실제 native stdout | RAW/C09_plan_admission/final_plan_validation.json |
| FINAL_SEAL_GUIDE 호환 invocation provenance | RAW/C09_plan_admission/final_plan_provenance.json |
| 성공했을 때만 생기는 행정 admission receipt | RAW/C09_plan_admission/final_run/ADMISSION_COMPLETE.json |
| 시도 도중 실패했을 때 남는 상태 | RAW/C09_plan_admission/final_run/FAILED.json |

시작할 때 final_run, bin_c09_plan_final, repo completion 디렉터리와 두 final_plan 파일이 모두 없어야 한다. 기존 C09_plan_admission/PREPARATION 및 prior_plan_*는 그대로 둔다. 새 source tree/git commit/push, archive, restore, 삭제를 수행하지 않는다.

## 실제 작업의 정확한 범위

1. 기존 검토 source와 권위를 확인하고 SCI/8 report의 정확한 bytes를 새 repo completion 디렉터리에 독점 생성한다.
2. q04_gate.rs의 한 번 등장하는 빈 SCIENTIFIC_SHA 상수만 실제 SHA로 교체한다.
3. preserved PLAN1.2를 출발점으로 version=1.3.0, nodes[3].status=VERIFIED_SCOPED와 q04_prior_plan/q04_prior_plan_sha256/q04_evidence/q04_evidence_sha256만 변경한다. 이전 Q03·수용·release_accepted·다른 node는 그대로다.
4. SSOT 제목을1.3으로 고치고, 기존 Q03 paragraph의 Q04 PLANNED 문장을 그 당시의 기록으로 표시한 뒤 제한된 scientific admission 문단만 덧붙인다. administrative full completion은 별도로 pending이다. 승인 표시 날짜는 client Asia/Seoul 기준으로 계산하여 KST를 명시한다. 실제 실행·provenance 시각은 UTC로 유지한다.
5. 다음 실제 build만 수행한다. Cargo/rustc는 PATH에서 찾은 실제 실행 경로를 기록한다. config/compiler overrides는 명시된 준비 환경과 다르면 거부한다.

    CARGO_TARGET_DIR=/home/cosmosapjw/metroflow_q04_native_economy_target_20261204 \
    CARGO_BUILD_JOBS=2 \
    cargo build --release --locked --offline --verbose \
      -p metroflow-control --bin metroflow --message-format=json

별도 compiler identity 호출은 rustc -vV, cargo --version, rustc --print sysroot뿐이다. 실제 compiler/cargo bytes와 stdout 해시, build 환경·profile·features·build-script 결과·실제 compiler artifacts를 기록한다. Cargo가 실제로 반환한 compiler-artifact마다 대응하는 emitted .d가 그 target source를 포함해야 한다. 실제 source 집합에 q04_gate.rs와 공유 strict_json.rs가 없으면 거부한다. compile source inventory는 actual non-sysroot dep-info와 intended .rs/manifest/lock/config를 구별하여 담고, registry manifest와 generated source도 포함한다. sysroot 전체를 source로 복사했다는 의미는 아니며 compiler/sysroot identity는 별도로 기록한다.

6. actual release binary를 새 bin_c09_plan_final로 정확히 복사하여 고정하고 아래 native argv를 실행한다.

    /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/bin_c09_plan_final/metroflow \
      plan validate --root /home/cosmosapjw/metroflow_q04_entry_closure_20261204

7. native exit0과 실제 ACTIVE_CONTRACT_VALIDATED/1.3.0 출력 후, 기존 frontend만 PYTHONPATH에 지정하여 다음 실제 호출의 stdout·stderr bytes가 native 호출과 완전히 같은지 비교한다.

    PYTHONPATH=/home/cosmosapjw/metroflow_q04_entry_closure_20261204/frontend/src \
    PYTHONNOUSERSITE=1 PYTHONDONTWRITEBYTECODE=1 \
    python3 -B -m metroflow.v1 \
      --bin-dir /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/bin_c09_plan_final \
      plan validate --root /home/cosmosapjw/metroflow_q04_entry_closure_20261204

Python executable은 helper를 실행한 sys.executable이다. 해당 frontend는 기존 metroflow_frontend.dispatch의 native forwarding만 한다. Python science fallback은 없다.

각 실제 invocation은 /usr/bin/time -v로 측정하며 .launch.json/.stdout/.stderr/.time/.exit를 저장한다. 물리 resource census와 혼동될 .execution.json/.rusage 파일을 만들지 않는다. final_plan_provenance는 executable_path/executable_sha256, argv, exit_code, stdout_path/stdout_sha256, plan_path/plan_sha256, scientific_gate_sha256 및 optional source_inventory_path/source_inventory_sha256를 실제 bytes에 결속한다. native exit가 nonzero라도 실제 provenance를 보존하고 중단한다.

## 현재 검증 상태와 종료 범위

준비 단계 검증은 AST parsing과 --help만이다. 실제 build, source mutation, native/forwarded positive admission은 미실행이다. C09_ADMISSION_PREPARATION.json에서 그 제한과 파일 해시를 확인할 수 있다.

helper가 끝나도 Q04 행정 마감은 완료되지 않는다. 출력은 scientific_scope_admitted=true, publication_and_backup_pending=true, full_q04_completion=false다. 20단계 정확한 push, C09/C10 실제 source/raw 복원, 외부 입력 closure 및 실제 cleanup 이후 외부 최종 seal은 별도 절차로 남는다.
