# C07 2 PASS

Q15-AUDIT c8b7199d138214d023ee89f15fd15743e3eb2042664301b6fec700c6d3aa4644

- 선행: `C03 3 PASS`(`0cd591665ca34fef2a397b183275365c439484e4dc6b9fbb280ceccf089ffded`).
- 재검증: `q14_review`(debug/release `7/7`), `q15_c07_frames_and_outputs`(debug/release `2/2`), `q13_frames`(debug/release `1/1`), `qim_spatial`(ignored bench 1) 통과. `frames.json`(`17c8fea5d6e77a6c42d407248aad8ee622fa47df25600b1b806209b72bdb7f5c`), `trip_csv.json`(`f2e423fc5354f7cd6afcd06638b63c8e9cc75c5e15bb1b4935e5f46561a0b9ad`), `html.json`(`388cce16aebaa50186d7382fad67a8ea6a72d4c5c6d1d21409ae732677503b50`), `audit.tsv`(`c8b7199d138214d023ee89f15fd15743e3eb2042664301b6fec700c6d3aa4644`).
- `TRIP-CSV`: 활성 `26,400 s` 캐시 적중 시 새 경로 `csv_bytes=2946595`, `sha256=f3852f1f646358c87156826db65e9109d59e77b9d1ebfbce951d803bd2e66fed`가 선행 생성본과 비트 일치(`first_csv_reused=False`, `second_new_path_hit_reused=True`). `HTML`: `--city` 누락 거부(`rc=2`), `feeder_2160` `1800 s` 새 실행/적중 동일(`2329075 B`, `6c5d617cab2cb83703acb04853f72925c701e27bbafe9d43afc742c7caf16223`).
