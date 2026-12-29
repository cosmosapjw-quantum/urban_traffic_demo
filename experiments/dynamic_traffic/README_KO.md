# MetroFlow  |  우회로 개통 뒤의 경로 선택과 외출 수요

2026년 12월 29일. [기준 저장소 ec2c763f](https://github.com/cosmosapjw-quantum/urban_traffic_demo/tree/ec2c763fdfcb5a01564d390280cdef4154f508f6)의 Rust 계산기를 사용했다. 이 폴더는 저장소 루트에서 `experiments/dynamic_traffic`이다. 별도 배포본에서도 같은 위치다. 계산과 집계는 Rust에서, 데스크톱·그림과 녹화는 Python에서 처리한다. 주거·일자리 재배치는 고정하고 서비스 목적 외출과 승용차 경로 선택을 함께 갱신했다.

## 바로 열기

저장소 루트에서 `python3 -m pip install "./frontend[studio]"`를 실행하면 `metroflow-ui` 또는 `metroflow-studio`로 세 도시를 열 수 있다. `metroflow-ui --studio --help`에 화면·녹화 옵션이 있다. 일반 JSON 파일을 인수로 주는 기존 명령은 그대로 유지된다.

이 파일이 있는 폴더에서 실행한다. Python 3.10 이상, Tk, Pillow 10 이상, Noto Sans CJK 및 DejaVu가 필요하다. 실행 시 네트워크나 별도 서버가 필요 없다.

```bash
python3 dynamic.py
python3 dynamic.py --city 0 --page river --png river.png
python3 -m unittest test_dynamic
```

`DYNAMIC_GUI_KO.md`에 조작법과 녹화법을 적었다. 영화 ZIP에는 세 MP4와 장별 시작 시각, 각 도시의 수요 기록이 있다. 저장소에는 같은 입력에서 녹화한 영상을 videos 폴더에 수록했다. 인코더와 글꼴 환경에 따라 압축 파일의 바이트는 달라질 수 있다. 그래프와 지도는 5분 간격 관측이며 개별 차량의 실시간 GPS 궤적이 아니다.

## 어떤 관측을 비교하는가

하천형 평일, 해안형 주말, 계곡형 평일은 각각 주민 10만 명의 서로 다른 가상 도시다. A는 기존 도로망, B는 기존 병목에 우회로를 추가한 도로망이다. 두 망에 같은 운전자 의사결정 모형을 썼다. 같은 요일의 하루를 매주 처음부터 계산하며 전주의 비용이 다음 주의 서비스 목적 외출 성향에 작용한다. 교체 문턱은 기본 5초이며 적응 정도에 따라 10초까지 커진다. 도로 폐쇄가 있어야만 경로를 바꾸게 하는 별도 제한은 쓰지 않았다.

| 관측 | 하천형 | 해안형 | 계곡형 |
|---|---:|---:|---:|
| 우회로 하루 통과 | 1,073 | 187 | 351 |
| 순방향 전체 단면의 하루 변화 | 0 | 0 | 0 |
| 외출 목표의 증가량 (명) | 0.145995 | 0.001528 | 0.056716 |
| 정수 교통량 불변 시작 주 | 0 | 0 | 0 |
| 잠재 수요 잔차가 0.00001명 미만이 된 주 | 14 | 8 | 13 |

각 도시의 주별 기록은 A와 B의 두 독립 하루 결과로 결정됐다. 다음 배정으로 바뀌면 계산기가 새 하루를 요청한다. 같은 정수 구간에서 목표가 유지되면 이후에도 이 구간을 벗어나지 않는다는 증명은 보고서에 있다. 해안형은 이미 정원까지 배정된 상태다. 별도로 배정을 한 명씩 달리한 세 경우는 인원 재배분에 민감했다. 이 경우는 첫 갱신까지의 민감도 실험이며 기본 시계열에 연결하지 않는다.

하천형에서 고정 경로로 완료한 24,150편도의 평균은 개통 후 0.758225초 증가했다. 환승 대기가 17,351.77인·초 증가해 순증가 18,311.13인·초 대부분을 차지했다. 동적 조건에서는 평균 0.009829초 감소했다. 경로를 바꾸지 못하게 해도 후자의 평균은 같았고, 다음 도로에 전달하는 속력만 종전 식으로 바꾸면 전자의 두 평균이 재현됐다. 교체를 허용하면서 경계 속력만 종전 식으로 되돌리는 조합은 실행하지 않았다. 한 도시의 특정 입력에서 얻은 조건부 결과다.

## 수치 재현

Linux에서 Rust와 Cargo, Bash, GNU coreutils, tar, xz, gzip 및 patch를 이용한다. 처음 빌드할 때 잠금 파일의 의존성이 필요하다. 아래 첫 절차는 보존된 13회 동적 모형 실행에 대해 22개 주 실험·교체 억제 파일과 4개 속력 대조 파일의 해시를 확인한 뒤 다시 집계한다. 두 번째 절차는 비용이 큰 24시간 계산까지 새로 수행한다. 새 임시 폴더를 만들며 기존 결과를 덮어쓰지 않는다.

```bash
cargo test --release --locked --bins
cargo test --locked --manifest-path rivertrace/Cargo.toml
bash reproduce.sh evidence
bash reproduce.sh rerun
```

주 실험 6회, 인접 배정 3회, 경로 변경 억제 2회, 같은 억제 조건에서 속력 복원 2회다. 별도 승객 계측 4회는 이 수에 포함하지 않았다. 경로 선택과 정수 일과의 불연속성 때문에 부동소수점 연산, 컴파일러, 외부 의존성이 바뀌면 다시 검증해야 한다. 원본 실행기의 SHA-256은 `01d60b56a803b8ca3debabc5fa83f8b42d4572846340ef47d10a91daf71a06dc`다. 동력학 대조 실행기는 `fb8707c44204914fe3d5cff3e768aac6cd1735e7d15f596f9d18c412cf7af6a9`다.

- `src/bin/weeks.rs`가 기존 수요 법칙을 호출한다. `weekly.csv`의 latent, target, quota, requested_service, completed_service는 각각 현재 의향, 비용에 따른 목표, 정수 배정, 실제 요청, 완료다. day_source는 해당 주에 쓴 원래 대표일이다. certificate.json에 반복 내역과 정수 구간 판정이 있다. probe 파일은 인접 배정 대조다.
- `results/primary`에는 실행별 288개 도로 집계와 요약이 있다. `runs.tar.xz`는 주 실험, 인접 배정과 경로 억제 양쪽 도로망의 원출력이다. `speed.tar.xz`는 속력 규칙만 바꾼 두 원출력이다. `fixed.tar.xz`에는 기존 고정 실험과 짧은 간격 재계산의 12개 원출력이 있다. `src/bin/compare.rs`로 계산한 하천형 네 조건은 `results/effects.csv`에 있다.
- `rivertrace/README_KO.md`의 방법으로 별도 사본에 관측 기능을 추가한다. `run_fixed.sh`와 `run_dynamic.sh`를 각각 사용한다. 고정 결과는 `rivertrace/results`, 동적 결과는 `rivertrace/dynamic`이다. 개별 편도·운행편·정류장과 승하차 차이를 함께 보존했다. 원시 동적 대조를 위해 압축을 푼 primary/river_weekday_s17의 A0/run.json과 B0/run.json을 별도 폴더에 base.json, alt.json으로 각각 복사한다. 원시 고정 대조는 fixed.tar.xz의 river_weekday_s17에 들어 있다.
- `results/speed.patch`와 `rivertrace/rides.patch`는 서로 독립인 실험이다. 원본 도로 모형에는 어느 것도 상시 적용하지 않는다.
- `report`에는 한국어 REVTeX 원고·그림·PDF가 있다. XeLaTeX, revtex4-2, xetexko, Noto Serif/Sans CJK KR로 조판한다.

```bash
python3 plot_week.py
python3 passenger.py rivertrace/results --dynamic rivertrace/dynamic --png report/passengers.png
cd report
xelatex -halt-on-error MetroFlow_Dynamic_20261229_KO.tex
xelatex -halt-on-error MetroFlow_Dynamic_20261229_KO.tex
```
