#!/usr/bin/env python3
"""bench.py: times Repomix and rattlemix on a folder.

Each command runs RUNS times after one warm-up run; it reports the median and best wall time and
the peak resident memory of the largest process it started (getrusage of the waited children).
Every run gets its own fresh Python child, so the memory peak is per run.

Usage: bench.py DIR RATTLEMIX [RUSTC_BUILD] > bench/results/NAME.json

Progress lines go to stderr, so stdout is one JSON document. Set REPOMIX_CJS to Repomix's
bin/repomix.cjs and RUNS to change the number of timed runs.
"""
import json, os, statistics, subprocess, sys, time

RUNS = int(os.environ.get("RUNS", "5"))
REPOMIX = ["node", os.environ.get("REPOMIX_CJS", os.path.expanduser("~/repomix-baseline/node_modules/repomix/bin/repomix.cjs"))]


def run_once(cmd, cwd):
    # A child Python measures one run, so ru_maxrss covers that run alone.
    probe = (
        "import resource,subprocess,sys,time,json;"
        "t=time.perf_counter();"
        "r=subprocess.run(sys.argv[1:],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL);"
        "w=time.perf_counter()-t;"
        "m=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss;"
        "print(json.dumps([w,m,r.returncode]))"
    )
    out = subprocess.run([sys.executable, "-I", "-c", probe] + cmd, cwd=cwd, capture_output=True, text=True)
    wall, rss_kb, code = json.loads(out.stdout)
    return wall, rss_kb, code


def bench(name, cmd, cwd):
    run_once(cmd, cwd)  # warm the page cache
    walls, rsss, codes = [], [], set()
    for _ in range(RUNS):
        w, m, c = run_once(cmd, cwd)
        walls.append(w)
        rsss.append(m)
        codes.add(c)
    res = {
        "name": name,
        "median_s": round(statistics.median(walls), 4),
        "best_s": round(min(walls), 4),
        "peak_rss_mb": round(max(rsss) / 1024, 1),
        "exit_codes": sorted(codes),
        "runs": RUNS,
    }
    print(json.dumps(res), file=sys.stderr, flush=True)
    return res


def main():
    if len(sys.argv) < 3:
        sys.exit("usage: bench.py DIR RATTLEMIX [RUSTC_BUILD]")
    target = sys.argv[1]
    rattlemix = sys.argv[2]
    out = "/tmp/bench-out.xml"
    results = {"target": os.path.basename(os.path.abspath(target)), "results": []}
    results["results"].append(bench("repomix (defaults)", REPOMIX + ["-o", out, "."], target))
    results["results"].append(bench(
        "repomix (identical mode)",
        REPOMIX + ["--no-security-check", "--no-git-sort-by-changes", "-o", out, "."], target))
    results["results"].append(bench("rattlemix", [rattlemix, "-o", out, "."], target))
    if len(sys.argv) > 3:
        results["results"].append(bench("same source, rustc -O", [sys.argv[3], "-o", out, "."], target))
    print(json.dumps(results, indent=1))


if __name__ == "__main__":
    main()
