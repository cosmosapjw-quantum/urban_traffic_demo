# R07 1 PASS

- $A_j = \max(0, S_j - O_j - R_j - H_j)$와 $B_j = \max(0, S_j - O_j)$를 엄격히 구별해 고리 흡수 충분조건 $P_B$를 증명하고, Q15의 파동 소진 술어 $P_{H0}$(`40201.901065 s`)와의 분리를 정식화했다.
- Lean 4: `r07_immediate_le_upper_space`, `r07_cycle_storage_impossibility`, `r07_no_exit_monotone_occupancy` (`0 sorry`).

Q16-PARENTS B03@1@b2e01d9b58801ef4f2bb65b30ab89280074392427152bd830d44cb6f70b23aa6,R03@1@e0eae21c9fc1695e29f55ba0c3ef22cb9664457283d9fb81189d552251509b53
Q16-AUDIT 865c894fb872828a61d52c06dbf9d17ff2d00f0c5dbe49c247da25f0f2e0da0f
