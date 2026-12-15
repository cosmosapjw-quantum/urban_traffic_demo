# Street fabric of 38 mapped towns (aggregate statistics only)

Data © OpenStreetMap contributors, available under the Open Database License (ODbL 1.0).
Regional extracts from download.geofabrik.de, fetched 2026-12-07.

What is here:

- `fabric/<key>.json`: one fingerprint per town (schema `metroflow_street_fabric_v1`,
  written by `tools/research/street_fabric.py osm`). Each holds aggregate statistics of
  three nested networks (drive, street, access) inside the urban mask of an 8 km window
  around the town's `place` node: degree shares, segment-length quantiles, stroke lengths,
  orientation order (global and per 1 km tile), junction geometry, block areas, depths and
  elongations from a 2 m raster, the main-road share and the size of main-road cells.
- `windows.json`: which extract and which window each town came from, the window's hash, and
  the size of every extract.

What is not here: no geometry. The extracts and the windows stay outside the repository; no
generator reads these files. They are a comparison sample: `tools/research/fabric_envelope.py`
places a generated city inside the range of a group of towns.

The towns (`tools/research/osm_cities.json`) are 7 Korean, 3 Japanese, 3 Dutch, 3 German,
3 English, 2 Spanish, 9 United States towns, and Tartu, Luxembourg, Limoges, Bhaktapur, Kandy,
Galle, Kairouan and Salto. Korean OSM coverage of minor streets is thinner than in the other
countries (about 2,000 highway ways per window), so Korean values understate the fine grain.

## Second pass (2026-12-08): fingerprints that calibrate the v2 generator

- `fab2/<key>.json`: one fingerprint per town, 111 towns (schema `metroflow_street_fabric_v2`,
  written by `tools/research/street_fabric_v2.py osm`), from the same 8 km windows plus the
  mapped land-use polygons of each window (`tools/research/osm_landuse.py`). Each holds, for
  the street network inside the urban mask: quantile functions (20 mid-mass levels) of block
  face area and elongation, segment and dead-end lengths, main-road lengths and sinuosity,
  through deflection and stem angle at junctions, main-road cell sizes (also by band of r / R);
  degree shares; orientation order; arterial crossings of the circles r = R/2 and r = R; land
  use shares by band and block mixes by district class (blocks without mapped land use count
  as residential; the mapped share is reported); and 1 km tiles with their own quantiles.
  Besides the aggregates a file names its town's `place` node (name, population, position of
  the label point), as `osm_cities.json` does. No street or land-use geometry.
- The towns added in this pass (73): 12 Korean, 2 Spanish, 2 Uruguayan, 12 Japanese (Shikoku
  and Chugoku), 3 Nepalese, 4 Tunisian, 14 English, 15 United States, 2 German, 4 Dutch,
  2 Estonian towns and Brive.
- `tools/research/fabric_calibration.py fab2/ OUT.json` combines them into the table that the
  v2 generator compiles in (`crates/metroflow-rust/data/fabric_calibration_v2.json`).
  Unlike the first pass, these aggregates are inputs of a generator, by the user's decision of
  2026-12-07; the generator is checked on towns left out of its table
  (`tools/research/fabric_validate.py`).
- Declared after the independent review of 2026-12-08: a v2 file also holds `mask.centre_offset_m`,
  the offset (on the 25 m grid of the measurement) from the label point to the peak of junction
  density, about which the bands of r / R are drawn, and the mask's area and radius R. With the
  label point it locates the town's centre to 25 m; it holds no street or land-use geometry.
