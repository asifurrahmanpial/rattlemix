# rattlemix

**[Repomix](https://github.com/yamadashy/repomix), rewritten in [Rattle](https://github.com/anthropics/rattle), Anthropic's verified systems language.**

Repomix packs a whole codebase into one file that you can hand to Claude or any other LLM. rattlemix does the same packing as one 326 KB static executable, with no Node, no `node_modules` and no libc. Rattle proves the whole program memory safe and free of undefined behavior, and its verified backend carries that proof down to the executable's bytes.

```
rattlemix [DIR] [-o FILE | --stdout]
```

- `DIR` is the folder to pack, the current folder if you leave it out.
- With no option, rattlemix writes `repomix-output.xml` in the current folder, as Repomix does.
- `-o FILE` (or `--output FILE`) writes to `FILE`, and `-o -` or `--stdout` writes to stdout.

The output is the XML that Repomix writes, so anything that reads Repomix's output reads
rattlemix's too. [docs/how-it-works.md](docs/how-it-works.md) explains how it gets the same bytes.

![Repomix vs rattlemix](bench/chart.svg)

## Numbers

Measured on a 4 vCPU Xeon (2.1 GHz) Linux sandbox, warm page cache. Repomix 1.19.0 on Node 22.24.0. Each time is the median of 5 runs (3 for the two largest).

| Repo packed | Output | Repomix, identical mode | Repomix, defaults | rattlemix | Speedup | Peak memory, Repomix → rattlemix |
|---|---|---|---|---|---|---|
| [anthropics/claude-code](https://github.com/anthropics/claude-code) | 6.1 MB, 3,479 files | 1.42 s | 1.72 s | **0.075 s** | 19x | 252 MB → **11 MB** |
| [anthropic-sdk-python](https://github.com/anthropics/anthropic-sdk-python) | 18 MB, 4,182 files | 1.38 s | 2.00 s | **0.086 s** | 16x | 328 MB → **11 MB** |
| [claude-cookbooks](https://github.com/anthropics/claude-cookbooks) | 75 MB, 613 files | 1.52 s | 2.39 s | **0.124 s** | 12x | 687 MB → **37 MB** |
| [anthropics/rattle](https://github.com/anthropics/rattle), `rattle/` folder | 211 MB, 33,130 files | 10.12 s | 14.30 s | **0.85 s** | 12x | 1,648 MB → **25 MB** |
| anthropics/rattle, whole repo | 689 MB, 57,812 files | fails | fails | **1.97 s** | | → **47 MB** |

- **Speedup** compares rattlemix with Repomix in identical mode. Against plain `repomix`, rattlemix is 17x to 23x faster.
- **The whole Rattle repo:** Repomix stops with "Output size exceeds JavaScript string limit" (exit 1, after 21 s in identical mode and 31 s with defaults). rattlemix streams the output, so it holds only the file tree and one file at a time.
- **Install size:** rattlemix is one 333,528-byte file. Repomix needs the Node binary (125 MB) and its `node_modules` (105 MB), about 690x more.
- **Rattle's O3 vs LLVM:** the same source built with `rustc -O` took 0.096 s, 0.097 s, 0.125 s and 1.06 s on the four rows above, so on these runs Rattle's verified O3 backend kept up with LLVM or beat it.

"Identical mode" is `repomix --no-security-check --no-git-sort-by-changes`, which writes exactly the same bytes as rattlemix. "Defaults" is plain `repomix`, which also counts tokens, scans for secrets and sorts files by git history, so it does more work than rattlemix. `bench/bench.py DIR BIN > bench/results/NAME.json` reproduces a row, and [bench/results/](bench/results/) has the raw numbers.

## Same output, byte for byte

rattlemix's output is byte-identical to `repomix --no-security-check --no-git-sort-by-changes --stdout DIR` on every folder we tried: anthropics/claude-code, anthropic-sdk-python, claude-cookbooks, modelcontextprotocol/servers, ccusage, and the `rattle/`, `x86-model/` and `skills/` folders of anthropics/rattle, plus a fixture of edge cases (nested `.gitignore` negations, `.git/info/exclude`, symlinks, BOMs, CRLF, empty and binary files, accented and mixed-case names). `bench/compare.sh DIR [BIN]` runs both and checks, and exits 1 if they differ.

## What is proved

`bazel build //:rattlemix` passes only if every proof checks, and it prints no axioms. That gives:

- **Memory safety and no undefined behavior** for every function in the crate (44 functions and their closures), with the proofs that Rattle generates for its Rust dialect. No out-of-bounds access or use after free is possible in the program as Rattle models it.
- **The executable matches the program.** Rattle's verified backend proves that the x86 machine code it emits, at O3, behaves as the program's MIR does. rattlemix calls no foreign code, so this theorem covers the whole binary.

What isn't proved: that rattlemix packs exactly what Repomix does (the byte-for-byte tests above check that), or that it never aborts. In Rattle's Rust dialect an overflow or a bad index still stops the program rather than misbehaving.

What is trusted, as Rattle's [threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md) says: Rattle's front end (source to MIR), its model of x86 and Linux, the AnTT proof checker, the processor and the kernel. Rattle is a research preview with known holes, so read this as "machine-checked against Rattle's model", not "bug-free".

## What it doesn't do (yet)

rattlemix ports Repomix's default XML packer. It doesn't read `repomix.config.json`, and it has no other output styles, `--include` or `--ignore` flags, token counting, secret scanning, git-history sorting, Tree-sitter compression, remote repos or MCP server. Files that aren't valid UTF-8 are skipped, where Repomix would try to guess their encoding. `.gitignore` files in folders above the target aren't read. Names outside Latin scripts sort by code point, where Node uses full Unicode collation.

## Building

You need [Rattle's compiler](https://github.com/anthropics/rattle/blob/main/rattle/README.md#building-from-source) built in a checkout of anthropics/rattle, and Bazel. Point `MODULE.bazel` at that checkout's `rattle/` folder, then:

```sh
bazel build //:rattlemix        # proves the crate, then builds it at O3
```

The first build also checks Rattle's standard library, which took 12 minutes here. After that, a rebuild takes about 20 seconds.

The source is plain Rust in Rattle's Rust dialect, so `rustc --edition 2021 -O src/main.rs` also builds it, without any proof.

## Credits

All design credit goes to [Repomix](https://github.com/yamadashy/repomix) by Kazuki Yamada and its contributors. rattlemix reimplements its packing behavior, and its default ignore list and output text come from Repomix, under its MIT license (see `NOTICE-repomix.txt`). Rattle is by Anthropic, under Apache-2.0. rattlemix is not affiliated with either.

## License

MIT
