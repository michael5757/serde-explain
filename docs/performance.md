# Import performance

The benchmark compares the 0.3.0 tag with the 0.4.0 implementation
on the same Windows x86-64 machine using rustc 1.100.1 and Cargo's optimized
bench profile. It measures decoding and report construction from memory.
There is no file, network or database I/O in the timed section.

| Workload | 0.3.0 | 0.4.0 | Change in median time |
| --- | ---: | ---: | ---: |
| 100,000 array elements, all valid | 5.030 ms | 4.645 ms | −7.7% |
| 100,000 array elements, 1% invalid | 6.409 ms | 5.819 ms | −9.2% |
| 100,000 array elements, 10% invalid | 14.436 ms | 14.016 ms | −2.9% |
| 100,000 array elements, 50% invalid | 48.794 ms | 48.599 ms | −0.4% |
| 1,000,000 valid JSON Lines records | 55.025 ms | 23.350 ms | −57.6% |

Each row is the median of three run medians. Each run verifies the expected
count, warms up once and times eleven iterations. Run order was new/old,
old/new, new/old. A change below 1% here is inconclusive. The test uses
short unsigned integers and booleans as type mismatches. It does not
measure strings, complex schemas, peak memory, file throughput or HTTP workloads.

The [per-run results](benchmark-runs.csv) include the median and minimum
in microseconds for each workload, version and round. The array test uses
`123` for a valid `u32` and `false` for a type mismatch. The JSON Lines
test repeats `123` followed by a newline and uses an empty callback.
Every iteration checks the accepted count. The table compares elapsed
time using `(new / old - 1) × 100`.

## Reproduce

Run `cargo bench --locked --bench import`. To reproduce the baseline, check
out tag v0.3.0 in a separate directory, copy [the driver](../benches/import.rs)
into its benches directory and add this entry to its Cargo.toml.

```toml
[[bench]]
name = "import"
harness = false
```

Run the same command in both directories with the same compiler, options
and machine load. The driver prints microseconds. Generate fresh results
for your own workload before making capacity decisions.

## What changed

The normal JSON Lines decoder now validates a complete successful line in
one pass. If the typed decoder stops on a data mismatch, the parser checks
the raw frame before deciding whether to count it as broken JSON. Custom
decoders still receive a prechecked frame. This explains why valid short
lines show the largest change.

Batch decoding preallocates space for accepted records with a 2 MiB cap on
the initial reservation. It can still grow. Root diagnostics reuse the
index prefix instead of allocating a second string. The benchmark does
not isolate each of these changes individually.
