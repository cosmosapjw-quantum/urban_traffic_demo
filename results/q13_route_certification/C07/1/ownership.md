Q12 at 0dfbe197 used law.py for the Fraction reference and generated NumPy schemes,
agent.py for registered proposals, adapter.py for jobs, validation and lane timing,
and collect_q12.py for reporting. The stored promotion decision was none.
No Python proposal, runtime, sandbox or learned policy is imported. The historical
adapter and its proposals remain on the source branch. The product CI and patch
tree contain no autosim_metroflow dependency.

q13_queue.rs compares exact eighth-vehicle recurrence and direct enumeration with
binary64 recurrence and a streaming prefix minimum at every step. The direct
quadratic expression is limited to short cases. The million-step conservation
test uses only linear scans. An injected one-step extra lag failed at the first
nonzero arrival. No scheme is promoted to the spatial QIM engine. The Python
candidate generator and job collection stay outside the release and are not
counted as Rust performance measurements.
