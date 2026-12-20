# MetroFlow v1.5.3

`v1.5.2`에서 확인된 네 가지 결함을 수리하고, 기존 `v1.5.2` 및 `Q13`·`Q10`·`Q09` 승인 기록·`docs/v1/PLAN.json`·`v1_qim_traversal_cache.rs`를 바이트 단위로 보존했다.

## 주요 수정 사항

1. **불변 경로 그래프 및 세대 격리 (`C02`)**: `CertifiedTdspGraph`와 `ReverseHFree`의 내부 필드를 비공개화하고, 원자적 `rebuild_from_expost`와 교차 세대 캐시/재시작 거부를 적용했다. 잘못된 입력(NaN/Inf/음수/역전 창) 재구축 시 기존 세대·다이제스트가 유지되며, 정식 재구축 후 `62.0 s` 최적 경로가 `Exact`로 복구된다.
2. **반열림 폐쇄 반올림 통일 (`C03`·`C04`)**: `ExPostGraph`와 `CertifiedTdspGraph`의 반열림 `[a, b)` 폐쇄 연산을 통일해 `160.0 s` 3자 `to_bits()` 일치를 확인했고, 기존 `54 s`(`76.49999999985448 s`) 회귀·미결 구간·검열 규칙을 그대로 유지했다(`801,164` 이중 API 및 `228,904` 독립 경로 재생 통과).
3. **혼용차로 순환 교착 방지 (`C05`·`C06 3`·`C08 2`)**: 기본 `CycleGuard::Causal`(`causal-scc-pigeonhole-v1`)과 상태·해시 동치 보존 최적화 1–8(`CgPosCert` 자기 검증 위반 순환 인증서 포함, `36,000->37,200 s` 구간 `3.295x` 단축, `0..43,200 s` `418.565 s`)을 적용했다. `feeder_2160` 12조합·4배출(`108,000 s`)에서 두 격자 모두 `locked_end=0`, 대중교통 `30,020/30,020`(`100%`) 완주, `stranded=0`을 달성했다. 구 `;cycle_guard=off` 대조군은 `locked_end=11,102`로 교착을 유지하며, 와이어 헤더 비트 12로 교차 모드 체크포인트 재개를 차단한다.
4. **종단 86,400초 관측 및 96프레임 감사 (`C07`·`C09 1`)**: 공통 `observe_state_digest`로 종단 `86,400 s` 상태를 복제·보간 없이 기록해 두 화면(`default_product`, `combined_dyadic_causal_dedicated`) 모두 96프레임(`900 s`–`86,400 s`) 순수 Rust 감사(`audit_language="rust"`, `unobserved_digest_times_s=[]`, `raw_ledger_mismatches=0`) 및 4뷰포트 Chrome 렌더링 점검을 통과했다.

## 정직한 성능·정책 한계 공시

- **혼용차로 지연**: `mixed_closure`는 교착 0과 대중교통 `100%` 완주를 달성했으나, 평균 대중교통 지연은 `6,564.94 s`(coarse) / `6,570.21 s`(fine)로 `dedicated_closed_closure`(`3,689.13 s`) 및 `dedicated_closure`(`2,566.64 s`)보다 여전히 높다.
- **무제어 동적 경로 후회값**: 교착 해소(`locked_end=0`, `on_road_end=0`) 후 `uncontrolled_q08_enroute_on`(`0..86,400 s`, 외출 경로전환 `30,929`건)은 `Q09`/`Q13`의 무한 상한 대신 유한 외출 후회 `[5,600.820, 5,675.561] s`를 기록했으나, `uncontrolled_q08_enroute_off`(`4,672.352–4,729.843 s`) 대비 **`PROVEN_REGRESSION`**이며 `spillback_enroute_on`(`4,688.401–4,725.229 s`) 대비 열세(`PROVEN_REDUCTION`)다. `fixed` 대조군과는 구간이 겹친다(`INCONCLUSIVE`).
- **체크포인트 무결성 참고 (`V02-M7`)**: `QIMSTAT4/5` 바이너리 형식은 `v1.5.2` 호환을 위해 내장 CRC 트레일러를 두지 않으므로 우발적 파일 손상은 외부 영수증 SHA-256으로 확인한다.
- **성능 (`C10` `ABBAAB+6P`, 1스레드 quiet host)**: `coarse` `A` 중앙값 `285.24 s`, `B` `297.29 s`, `6P` `249.79 s`(RSS `168.6 MB`, `holds=3,589`); `fine` `A` `299.76 s`, `B` `295.61 s`, `6P` `264.08 s`(RSS `178.2 MB`, `holds=3,779`). CUDA 및 Python 계산 백엔드는 포함하지 않는다.

## Linux x86_64 설치

동일 태그의 소스와 배포 자산을 준비한다. Ubuntu 24.04, Python 3.12, `tar`, `zstd`, `pip`를 사용한다.

```bash
sha256sum -c SHA256SUMS
mkdir metroflow-1.5.3
tar --zstd -xf metroflow-v1.5.3-x86_64-linux-cli.tar.zst -C metroflow-1.5.3
tar --zstd -xf metroflow-v1.5.3-x86_64-linux-python-frontend.tar.zst -C metroflow-1.5.3
cd metroflow-1.5.3
sha256sum -c ../installed.sha256
python3 -m venv env
env/bin/python -m pip install --no-cache-dir ./frontend
bin/metroflow plan validate --root "$SOURCE"
bin/metroflow-q14-release-gate --root "$SOURCE" --require-approved
env/bin/python -IB -m metroflow_frontend example/spatial.json --html --time-replay example/temporal.json --sha256 "$(sha256sum example/spatial.json | cut -d' ' -f1)" > view.html
```

`SOURCE`는 압축을 푼 `v1.5.3` 태그 소스 경로다. 공간 자료 `example/spatial.json`은 종단 `86,400 s`까지 관측된 **96개 프레임**을 포함한다.

## v1.5.2 롤백 안내

기존 자료와 체크포인트를 보존하고 별도 디렉터리에 `v1.5.2` 자산을 복원해 `SHA256SUMS`와 `installed.sha256`을 대조한 뒤 `bin/metroflow-q13-release-gate --root <v1.5.2_source> --require-approved`로 확인한다. `v1.5.3`의 `;cycle_guard=off` 체크포인트는 헤더 비트 12로 인해 `v1.5.2`에서 거절되므로 롤백 시 `t=0`부터 재실행한다. `v1.5.2`에는 결함 1–4(95프레임 제한, 혼용차로 교착 포함)가 남아 있다.
