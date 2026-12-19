# MetroFlow v1.5.2

분 경계에서 76.5초인 합법 경로를 배제하고 130.5초를 최적이라고 인증한 결함을 고쳤다. 기존 v1.5.1의 최적성 인증은 다시 검사해야 한다. 경로 비용은 순차 binary64 초 단위다. 탐색 예산이 끝난 통행은 미결 구간으로 남기고 관측 종료 전 도착하지 않은 통행의 후회값 상한은 무한대로 둔다.

10만 명 시뮬레이션에서 혼잡 전파 ON과 OFF의 실현 결과가 같았다. 고정 정책과 두 정책의 후회값 구간은 겹친다. 혼잡 전파 ON은 무제어 ON보다 전체와 피크 모두에서 후회값이 작았다. 폐쇄된 혼용 차로 대조군의 교착은 남아 있다. 기존 CPU 합산과 물리 모형을 유지하며 지도 거리변환에 Rust CPU 최적화를 적용했다. CUDA는 포함하지 않는다.

## Linux x86_64 설치

동일 태그의 소스와 배포 자산을 준비한다. 자산 디렉터리에서 다음 명령을 실행한다. Ubuntu 24.04, Python 3.12, tar, zstd 및 pip를 사용한다.

```bash
sha256sum -c SHA256SUMS
mkdir metroflow-1.5.2
tar --zstd -xf metroflow-v1.5.2-x86_64-linux-cli.tar.zst -C metroflow-1.5.2
tar --zstd -xf metroflow-v1.5.2-x86_64-linux-python-frontend.tar.zst -C metroflow-1.5.2
cd metroflow-1.5.2
sha256sum -c ../installed.sha256
python3 -m venv env
env/bin/python -m pip install ./frontend
bin/metroflow plan validate --root "$SOURCE"
bin/metroflow-q13-release-gate --root "$SOURCE" --require-approved
env/bin/python -I -m metroflow_frontend example/spatial.json --html --time-replay example/temporal.json --sha256 "$(sha256sum example/spatial.json | cut -d' ' -f1)" > view.html
```

SOURCE는 압축을 푼 태그 소스 경로다. 실행 파일과 프런트엔드는 별도 디렉터리에 설치한다. 공간 자료는 관측된 95개 프레임을 담고 마지막 86,400초는 관측되지 않았다. 이전 버전 복원 시 기존 자료를 보존하고 별도 경로에서 v1.5.1 자산과 체크섬을 확인한다. 복원본의 경로 인증에는 54초 반례가 남는다. v1.5.0 태그는 Q09 배포 상태가 아니다.
