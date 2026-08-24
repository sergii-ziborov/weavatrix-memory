# Node.js and Bun benchmark snapshot

This file is generated. Every number below was produced by the
[weavatrix-benchmarks](https://github.com/Weavatrix/weavatrix-benchmarks)
harness and copied out of its recorded run; none of it is typed by hand.
That repository states the rules every suite obeys, including what each
row had to prove equal before it was allowed to be timed.

**Question.** How fast is compiling a bounded agent context out of bitemporal, evidence-carrying facts?

**Competitor.** `graphology`

| Property | Value |
| --- | --- |
| Measured | 2026-08-24 |
| Platform | win32 x64, 10.0.26200 |
| CPU | Intel(R) Core(TM) Ultra 7 255U (14 logical cores) |
| Memory | 47.5 GiB |
| Rounds | 7 measured, after 2 warm-ups, alternating order, median reported |
| Independent runs | 3 per suite, each in a fresh process; the table shows the median and the spread |
| Package | weavatrix-memory 0.3.3 |

## node 24.15.0

Corpus: `[{"nodes":10000,"facts":9999}]`

| Contract | Parity | Weavatrix | Competitor | Result |
| --- | --- | ---: | ---: | ---: |
| depth-2 neighborhood node ids on a directed chain | identical sorted node ids | 0.064 ms | 0.003 ms | competitor 20.00x faster |

## bun 1.3.14

Corpus: `[{"nodes":10000,"facts":9999}]`

| Contract | Parity | Weavatrix | Competitor | Result |
| --- | --- | ---: | ---: | ---: |
| depth-2 neighborhood node ids on a directed chain | identical sorted node ids | 0.066 ms | 0.007 ms | competitor 9.09x faster (7.69x–10.00x) |

## Reading these rows

- **depth-2 neighborhood node ids on a directed chain** — graphology measures the overlapping topology query only; Weavatrix also filters temporal validity, enforces a token budget, and materializes the bundle with provenance. A depth-2 walk on a chain reaches five nodes, so the competitor median sits at timer resolution: read this row as "graphology wins the topology-only query", not as a calibrated multiple

## Reproduce

```console
git clone https://github.com/Weavatrix/weavatrix-benchmarks
cd weavatrix-benchmarks && npm ci
node run.mjs --suite=memory
bun run.mjs --suite=memory
node export.mjs
```

CPU, memory bandwidth, filesystem, antivirus, and JavaScript engine
version all move these timings. Treat them as a reproducible snapshot of
the environment above, not as a universal result.
