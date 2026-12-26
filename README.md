# XDPD: Capability Acquisition Engine

[![Crates.io](https://img.shields.io/crates/v/xdpd)](https://crates.io/crates/xdpd)
[![docs.rs](https://img.shields.io/docsrs/xdpd)](https://docs.rs/xdpd)
[![CI](https://github.com/pratikacharya1234/XDPD-Capability-Acquisition-Engine/actions/workflows/ci.yml/badge.svg)](https://github.com/pratikacharya1234/XDPD-Capability-Acquisition-Engine/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](xdpd/LICENSE-MIT)

Learning by growing an instruction set, not storing data.
No neural networks. No separate storage. No GPU. Zero dependencies.

```
cargo add xdpd
```

## What It Does

```
Observation Stream -> Pattern Detection -> Subroutine Compilation -> DP Composition -> Execution
                                     |
                             subroutine table (the memory)
```

Starts with 5 primitives: `Load`, `Output`, `Seq`, `Call`, `Ret`. All other capabilities are learned.

## v0.4.0 verification

[Release notes and compatibility changes](docs/v0.4.0.md) cover strict
snapshot loading, checked expansion, read-only scoring and deterministic ties.

All 69 Phase 8.1 tests and one additional release regression pass. An independent
solver checked 64 skill subsets and every binary input of length 0–6 against
both composition paths. Across **16,256 comparisons** we observed zero
optimal-cost mismatches and zero reconstruction failures.

On an AMD Ryzen 7 8840HS (Linux x86-64), local median scoring latency
was 33.489 µs in Phase 8.0 and 18.307 µs in Phase 8.1. The release-mode
probe used 32 arithmetic skills, 128 tokens and three processes per revision,
each with one warmup and 11 measured batches of 500 operations. These are
medians of process medians under uncontrolled scheduling. The probe covers
the scan path only. See [methodology and ranges](docs/phase-8.1.md).

## Historical benchmarks on real data

Read this before the demo numbers below it.

| Benchmark | Data | XDPD | Baseline |
|---|---|---|---|
| [Log template mining](examples/logbench/) | loghub, 6 sets, **parameters frozen first** | 62.1% mean GA | **Drain3 65.5%** |
| [Log template mining](examples/logbench/) | loghub, 6 development sets | 86.6% mean GA | **Drain3 88.9%** |
| [Numeric anomaly detection](examples/tsbench/) | NAB, 4 series | 0.772 mean F1 | **rolling z-score 0.962** |

Both benchmarks are runnable and fetch their own data; the Drain3 baseline is
run, not quoted. Template mining wins 2 of 12 datasets and loses the mean by 3.4
points on the clean evaluation — a large improvement over the 32.4% / 1.6% it
started at, and still not a win. Numeric anomaly detection loses outright.

See [docs/ARCHITECTURE.md §I.5](docs/ARCHITECTURE.md) for what that does and
does not leave standing.

## Demo Results — synthetic data, not a benchmark

The numbers below are exact arithmetic on **sequences this project made up**,
counted at the program level. They show the mechanism works. They are not
measurements against real-world data and must not be read as any.

101 tokens across 3 domains. 38 observations. 4 skills learned.

| Metric | Value |
|---|---|
| Naive operations | 202 |
| Learned operations | 11 |
| Operations saved | 94.6% |
| Encoded compression | 18.36x |
| Anomaly detection | 6/6 correct |

The [cost model](docs/phase-8.1.md) excludes the final return and counts a call as one opcode.

Reproduce it: `cd examples && cargo run --release`.

## Generalization (synthetic)

Skills store a value-free structural template, not a frozen copy of one
instance — `[0,2,4,6,8]` and `[100,102,104,106,108]` both compile to the
*same* skill because they share a shape (delta=2, len=5), not because they
share values. The demo trains on exactly one seed sequence per pattern
shape, then tests against same-shape sequences it never observed, plus a
control group of different shapes it should reject:

| Test | Result |
|---|---|
| Hit-rate on unseen same-shape values | 8/8 (100%) |
| False positives on non-matching shapes | 0/3 |

```rust
let mut learner = Learner::new();
for _ in 0..3 {
    learner.observe(&vec![0, 2, 4, 6, 8]); // trains on this instance only
}
assert_eq!(learner.skill_count(), 1);

// Never observed, same shape — still compresses to a single Call.
let (_, ops) = learner.generate(&vec![9000, 9002, 9004, 9006, 9008], true);
assert_eq!(ops, 1);
```

Full table (including the control group and how each case is constructed)
is in PHASE 6 of `examples/src/main.rs` — `cd examples && cargo run --release`.

## Quick Start

```rust
use xdpd::{Learner, Token};

let mut learner = Learner::new();
learner.observe(&vec![0, 2, 4, 6, 8]);
let (output, ops) = learner.generate(&vec![0, 2, 4, 6, 8], true);
println!("{:?} in {} ops", output, ops);

// The subroutine table is the only memory — persist it across restarts:
learner.save_to_file("skills.tsv")?;
```

## Run the Demo

```bash
cd examples && cargo run --release
```

## Run the LLM Proxy

```bash
cd examples/gateway && cargo run --release
# Then: curl -X POST http://localhost:8080/v1/chat/completions \
#   -H "Content-Type: application/json" \
#   -d '{"model":"gpt-5.6-sol","messages":[{"role":"user","content":"hello"}]}'
```

## Documentation

| Document | Description |
|---|---|
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Design rationale, data flow, VM internals, design decisions |
| [RESEARCH.md](RESEARCH.md) | Gap analysis, research findings, hypothesis, honest limitations |
| [CHANGELOG.md](CHANGELOG.md) | Version history — what actually changed and why |
| [examples/README.md](examples/README.md) | Demo walkthrough with full output |
| [examples/logbench/](examples/logbench/) | Log template mining vs Drain3 on 12 loghub datasets — measured, XDPD wins 2 |
| [examples/tsbench/](examples/tsbench/) | Anomaly detection vs rolling z-score on NAB — measured, XDPD loses |
| [examples/gateway/](examples/gateway/) | LLM inference proxy demo — runnable, not production-hardened |
| [docs.rs/xdpd](https://docs.rs/xdpd) | API documentation |
| [crates.io/crates/xdpd](https://crates.io/crates/xdpd) | Library package |

## Project Structure

```
XDPD/
├── xdpd/               # the crate — published on crates.io as `xdpd`
│   ├── src/lib.rs
│   └── README.md       # crate-level README (shown on crates.io/docs.rs)
├── docs/
│   └── ARCHITECTURE.md
├── examples/
│   ├── gateway/        # LLM inference proxy demo
│   ├── logbench/       # real-data benchmark vs Drain3 (loghub)
│   ├── tsbench/        # real-data benchmark vs z-score (NAB)
│   ├── src/main.rs     # CLI benchmark + generalization test
│   └── data/           # Sample CSV
├── AGENTS.md
├── .github/workflows/ci.yml
├── CHANGELOG.md
├── RESEARCH.md
├── LICENSE-MIT
├── LICENSE-APACHE
└── README.md
```

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
