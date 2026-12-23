# Benchmark results

One file per repo that `bench/bench.py` timed, as the table in the main README reports it. Each
entry gives the median and best wall time over `runs` timed runs (after one warm-up run), and the
peak resident memory of the largest process.

| File | Repo packed |
|---|---|
| `claude-code.json` | anthropics/claude-code |
| `anthropic-sdk-python.json` | anthropics/anthropic-sdk-python |
| `claude-cookbooks.json` | anthropics/claude-cookbooks |
| `rattle-compiler.json` | the `rattle/` folder of anthropics/rattle |

The whole anthropics/rattle repo has no file here, because Repomix exits with an error on it
("Output size exceeds JavaScript string limit"), so `bench.py` has nothing to compare there.

Machine: 4 vCPU Xeon at 2.1 GHz, Linux, warm page cache. Repomix 1.19.0 on Node 22.24.0.
"same source, rustc -O" is `src/main.rs` built with `rustc --edition 2021 -O`, without Rattle.
