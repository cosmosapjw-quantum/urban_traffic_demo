# A08. Native anchor-clock adaptive routing

A05의 사건 순서를 QIM native engine에 연결했다. Q05 설계의 고정 출발-전용 모드와 새 유한 기억, 즉시 반응, 고정 활동도 모드는 서로 다른 canonical spec을 갖는다. 같은 새 도로 모형으로 en-route만 끈 matched arm도 새 출발 경로 평가와 내부진화를 사용한다. 새 모드의 기계적 연결은 자유 통과시간·출구속도·다음 링크 진입속도를 공유하는 도로 내부와 명시한 stop-line 경계 근사에 한정한다.

Native 모델은 기호 시각을 임의 microstep으로 반올림하지 않는다. 기존 CFL과 receiving 순서상 한 road call에서 새로 들어온 원자는 큐에 삽입된 뒤 그 call 안에서 다시 방출되지 않는다. 각 수락된 사건에서 차량 ID, 현 링크·offset, enter time과 미예약 head를 검사한 뒤 그 링크의 미래 suffix만 바꾼다. 정보 release, heap offer, 외부 sink가 들어간 때는 기존 anchor 스케줄러가 계산 구간을 자른다. 그 사이의 독립적 내부 진입은 실제 event 시간 순서로 처리한다. 미래의 끝점 occupancy를 의사결정 비용으로 쓰지 않는다. 보고 시도에는 성공 여부와 독립된 cap이 있다. RNG는 현재 결정 정책에서 소비되지 않는다.

재현 명령은 `cargo test --locked -p metroflow-rust --features native-cli --lib adaptive_route -- --nocapture`다. 2차량 개입의 dt=5, 2.5, 1.25 s 각 두 arm에서 결정 전 355 s checkpoint→405 s와 결정 후 405 s checkpoint→650 s의 전체 native canonical bytes가 uninterrupted와 같았다. 6/6 arm 모두 동일 수요 2/2 차량을 완료했다. source 300 s, release 360 s, 결정 382.9 s는 독립적으로 읽힌다. probe의 미래 realized 값은 실제 road exit을 관측한 뒤에 채워진다. 결정시점과 road exit 사이의 잔여시간을 같은 구간의 예측과 비교한다. 자세한 출력은 A05 feedback_witness.json, source·test identity는 native_receipt.json에 있다.

A10의 짧은 상태 준비 대조와 A11의 고정 수요 도시 실험은 별도 근거다. 이 노드에서 확인한 근거는 영구적인 네트워크 단절 복구, 전 도시 leader/gap 동역학, 실제 운전자 행동의 교정 여부를 결정하지 않는다.
