// Standalone, so the same probe links against either revision. See docs/phase-8.1.md.
use std::{hint::black_box, time::Instant};
use xdpd::{compose, Learner, PatternShape, Skill};

fn main() {
    let mut l = Learner::new();
    for t in 0..32 {
        l.vm_mut().add_skill(Skill::new(
            format!("s{t:02}"),
            PatternShape::Arithmetic { delta: t, len: 4 },
        ));
    }
    let input: Vec<u32> = (0..32)
        .flat_map(|i| [100, 100 + i, 100 + 2 * i, 100 + 3 * i])
        .collect();
    let (raw, n) = l.generate(&input, false);
    let (out, m) = l.generate(&input, true);
    assert_eq!(raw, input);
    assert_eq!(out, input);
    println!("costs {n} {m} score {}", l.check_anomaly(&input));
    for scoring in [false, true] {
        let mut samples = Vec::new();
        for batch in 0..12 {
            let now = Instant::now();
            for _ in 0..500 {
                if scoring {
                    black_box(l.check_anomaly(black_box(&input)));
                } else {
                    black_box(compose(l.vm().subroutines(), black_box(&input)));
                }
            }
            if batch > 0 {
                samples.push(now.elapsed().as_nanos() / 500);
            }
        }
        samples.sort_unstable();
        println!("scoring={scoring} median {} ns", samples[5]);
    }
}
