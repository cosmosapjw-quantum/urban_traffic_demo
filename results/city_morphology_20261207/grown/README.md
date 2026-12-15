# Grown generator: comparison with mapped towns and robustness

Written by `atlas_grow` (styles `patch-*` of `metroflow-morph-city`) at the commit that adds
this directory; see `docs/research/CITY_MORPHOLOGY_20261207.md`, sections 4 and 5.

- `envelope_flat_s11.json`: the five town types on flat terrain, seed 11, 12 km domain,
  100,000 residents. For each: identity, receipt summary, the frozen checks, and every one of
  27 fingerprint statistics against the range (minimum to maximum, widened by 10 % of the range)
  and the median of the type's group of mapped towns.
- `sweep.json`: 5 types × 5 terrains × 4 seeds. Emitted cities with their identity, size,
  generation time and the checks they fail (only the two 2.5 s-lane checks, by design);
  refused cities with the generator's error message.
- `fabric/<type>_flat_s11.json`: fingerprints of the five envelope cities
  (`tools/research/street_fabric.py city`), and `fabric/lattice_composite_river_s11.json`
  for the lattice baseline. Generated geometry only; no mapped data.
