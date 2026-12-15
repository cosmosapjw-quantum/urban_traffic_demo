# Repair5 evidence

The original log bytes are preserved as gzip files because test logs intentionally contain trailing blank lines. Decompressing each file reproduces the SHA256 recorded in compressed_logs.json and repair5_verification.json. The uncompressed originals remain in the raw backup. No output line was trimmed or edited.

The initial repair5_road log is a syntax-only compile failure; partition_native_probe is the pre-change physical assertion failure. The v2 logs are the actual passing test/build outputs. Local implementation verification does not grant city entry.
