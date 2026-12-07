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
