# C07 repair supplement — accepted input types and private route ownership

The single independent C09 review was started while C07 executions ran. It found two implementation defects at C06; neither was erased by the previously passing finite fixtures.

## 1. Parsing changed integer arithmetic

A point-queue trace with two distinct atoms, send rate0.5, and JSON integer event times9007199254740993 and9007199254740994 has integer difference1 in the original Python observer. It yields one approach violation with worst excess0.5. C05 eagerly decoded the times as binary64, changing the difference to2 and incorrectly returning no violation. The alternate times2^53 and2^53+1 with rate1 give the opposite error. This is a parsing/domain failure, not a counterexample to the binary64 certification proof.

The repaired input contract requires finite JSON float tokens for every consumed physical scalar: dt, wave_speed, group length/receiving/send/storage, class maximum speed, signal cycle/green/offset, offer times, and event start/end times. Decimal/exponent spelling is required (e.g.1.0 or1e0). Small integer tokens are also rejected there; no silent conversion is claimed. IDs/indices remain integers. Footprints retain the explicitly checked CPython3.12.3 integer/float sum contract. Unused coefficients remain finite numeric metadata.

A lexical scan precedes Value parsing because serde_json can turn integer overflow, and the integer spelling-0, into floating Number values. Oversized integer tokens and-0 are rejected; use0 for integer zero or-0.0 for floating zero. Value schema checks then precede typed Case decoding. These checks are linear in input bytes. The algorithmic contract applies to the accepted domain, not arbitrary Python integer arithmetic.

All159preserved test cases already use float tokens in the guarded physical fields; the five deliberate integer footprints remain supported. Repaired native CLI tests and finite parity are recorded separately from C06.

## 2. Retained Arc was not necessarily shared

C05 excluded extra_routes from private capacity accounting as shared. Dynamic routing uses Arc::make_mut. A later committed-route update could leave the retained old buffer as sole owner of its old route payload, invalidating that ownership premise and causing avoidable COW.

Repair: before admitting a reused private buffer, replace its route handle with one process-wide immutable empty Arc singleton. The original Clone mode still drops its old buffer. The retained workspace is deliberately incomplete until the next exhaustive refresh.

Let N(W) denote this private normalization and R(S,W) the full refresh. Every semantic field, including extra_routes, is assigned from S, so R(S,N(W)) is bit/sequence equivalent to S. Thus the preview simulation proof is unchanged. Between uses, historical route payloads are absent from the private buffer; the remaining owned Vec/VecDeque backing is counted and evicted above64MiB. The singleton has zero vector backing and fixed process-wide header allocation, explicitly outside the private-backing bound. Active temporaries, committed capacity and process RSS remain outside that theorem.

Regression checks cover accepted/rejected reuse, four-worker mode, returning the committed registry strong count to1, unchanged Arc/nested-path allocation under subsequent make_mut, release of a sole-owned oversized historical payload, and exact reacquisition on refresh.

## Provenance boundary

C05 full-day and C05 save/resume outputs retain their original binary identity. They are not relabeled as executions of repaired code. Repaired binaries are pinned by C06 base commit, C07 patch SHA and exact changed-file hashes before build, then exercised in a fresh checkpoint continuation to86400s and matched loaded cost comparisons. The final C07 commit binds the same source files to their results. There is no change to the road law, event order, state wire format or scientific acceptance thresholds.
