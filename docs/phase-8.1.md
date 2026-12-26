# Phase 8.1 — Cost, scoring and composition

## Contract

1. **Encoded program cost** counts top-level opcodes excluding the common terminal
   Ret. Each literal needs Load and Output. Each Call costs one, including its
   name and positional operands. Reuse pays one per invocation. This counts
   instructions, with no estimate of operand bytes. The DP considers literal
   emissions and installed skills only. It does not search arbitrary VM programs.
2. **Execution cost** is VM::instruction_count, including each Call, expanded
   body and all returns. A four-token repeat costs one encoded call and executes
   11 instructions versus nine for literal emission. Seq counts once regardless
   of length. Neither count measures elapsed time.
3. **Storage** can be measured in serialized library bytes. Skill and shape
   instruction_count describe compiled body size including Ret. Pattern::complexity
   describes body opcodes excluding Ret. Repeats previously included it.
4. **Amortized reuse** requires consistent units. For example, divide library
   bytes plus all serialized program bytes by the number of invocations.
   There is no program byte codec here. Large parameter lists or infrequent
   reuse can outweigh savings. Acquisition uses frequency, alignment and
   reinforcement rather than optimizing amortized cost.

Raw cost is 2N even with no skills. The literal path is always available,
so optimal encoded cost cannot exceed raw cost. Costs use saturating arithmetic.
For nonempty input every valid step costs at least one. Empty input costs zero
and scores 1.0. Otherwise the score is raw divided by optimal cost, with
no clipping. Recalibrate downstream thresholds using development data only.

## State and deterministic decisions

check_anomaly borrows &self and only plans. There is no learner clone, reset,
observation or execution. Explicit generate still resets and runs the VM,
reinforcing executed calls. Ordinary mutable callers remain compatible.
Code storing an exact method pointer may need a shared receiver type.

Both paths process predecessors in ascending order and update only on lower
cost. Thus the earliest start of the final step wins ties, recursively.
For an equal span choose the smallest Rust string key across matching buckets.
Parameters follow slot or unit order. The index activates at 256 entries and
now probes repeats with count one. Skill listing and equal-hit widening use
name ties. Ties can change which skill is reinforced. Snapshot bytes and
acquisition notification order need not be sorted. V1/V2 formats are unchanged.

## Verification against 815b526

The original 63 tests passed before edits. All 69 passed in debug and release.
Core and demo formatting and strict all-target Clippy passed. All five release
builds succeeded. No dependencies were added.

With a length-three constant skill, [1,2] changed from 5/4 to 4/4 and the
score from 1.25 to 1. Scoring [9,9,9] previously incremented uses from
zero to one. It now stays zero. Across 200 scores the test compared saved
skills, frequency and observation history, pending data, signatures, decay
ticks, alignment buffers, registers, program, output, error and stack state.
Two explicit matching calls increased uses to two and strength from 10 to 14.

The test-only recursive solver independently recognizes six fixtures using
direct prefix predicates. All 64 subsets times 127 binary sequences of length
zero through six gave 8,128 optima. Both production paths matched in 16,256
comparisons with identical programs and exact output. This is bounded evidence.

## Local release measurements

Same local inputs and unchanged tsbench and logbench configurations on both
revisions. No dataset downloads or threshold tuning.

| Measurement | 8.0 | 8.1 |
|---|---:|---:|
| Synthetic demo raw / learned ops, 101 tokens | 208 / 11 | 202 / 11 |
| Probe raw / learned ops, 128 tokens | 257 / 32 | 256 / 32 |
| Probe anomaly ratio | 8.03125 | 8.0 |
| NAB machine temperature F1 | 0.851 | 0.852 |
| Request latency / CPU / NYC taxi F1 | 0.549 / 0.697 / 0.990 | 0.549 / 0.697 / 0.990 |
| Mean F1, four series | 0.772 | 0.772 |
| Log grouping accuracy, mean of 12 rounded percentages | 74.35% | 74.35% |
| Log raw / learned ops | 339790 / 35868 | 339790 / 35868 |
| Composition median µs (range of run medians) | 26.374 (18.408–27.320) | 18.274 (18.207–25.334) |
| Scoring median µs (range of run medians) | 33.489 (33.051–35.740) | 18.307 (18.219–18.318) |

Rolling z-score averaged 0.962 and won all four series. Logbench reproduced
all 22,071 claimed lines out of 24,000 input lines on both revisions.
The 12-dataset aggregate differs in scope from the six frozen datasets.
No new Drain3 results. Reproduce with cargo run --release in examples and
examples/tsbench, and in examples/logbench passing each data/*structured.csv
separately after --.

For latency use the same examples/phase81.rs from this revision against each
release library. From the repository root run

```sh
cargo build --locked --release --manifest-path xdpd/Cargo.toml
rustc -O --edition 2021 examples/phase81.rs --extern xdpd=xdpd/target/release/libxdpd.rlib -o xdpd/target/xdpd-probe
xdpd/target/xdpd-probe
```

32 arithmetic skills, 128 fixed tokens, 500 operations per batch, one warmup
and 11 measured batches per process. Process order was old/new/new/old/old/new.
The table reports medians of three run medians. Local CPU scheduling was
uncontrolled. This small scan-path probe cannot establish general speedups.
