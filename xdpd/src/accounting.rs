use super::*;
use PatternShape::*;

fn add(l: &mut Learner, name: &str, shape: PatternShape) {
    l.vm_mut().add_skill(Skill::new(name.into(), shape));
}

#[test]
fn encoded_cost_excludes_returns_and_bodies() {
    let mut l = Learner::new();
    for installed in [false, true] {
        if installed {
            add(&mut l, "a", Constant { len: 3 });
        }
        for seq in [&[][..], &[1], &[1, 2]] {
            for learned in [false, true] {
                let (out, cost) = l.generate(seq, learned);
                assert_eq!(out, seq);
                assert_eq!(cost, 2 * seq.len() as u64);
                assert_eq!(l.vm().instruction_count(), cost + 1);
            }
            assert_eq!(l.check_anomaly(seq), 1.0);
        }
    }
    assert_eq!(
        l.generate(&[9, 9, 9, 4, 4, 4], true),
        (vec![9, 9, 9, 4, 4, 4], 2)
    );
    assert_eq!(l.vm().instruction_count(), 7); // two Call/Seq/Ret triples plus Ret
    assert_eq!(l.skills()[0].uses, 2);
    assert_eq!(l.skills()[0].strength, 14);
    assert_eq!(raw_cost(usize::MAX), (usize::MAX as u64).saturating_mul(2));
}

#[test]
fn scoring_preserves_live_state_and_library() {
    let mut l = Learner::new();
    l.observe(&[3, 4, 5]);
    l.observe_chunk(&[42, 43]);
    add(&mut l, "a", Constant { len: 3 });
    l.vm_mut().load_program(vec![
        Instr::Load(7),
        Instr::Output,
        Instr::Call("missing".into(), vec![]),
    ]);
    l.vm_mut().run();
    let snapshot = |l: &Learner| {
        let mut bytes = Vec::new();
        l.vm.save_skills(&mut bytes).unwrap();
        (
            bytes,
            l.window.clone(),
            l.freq.clone(),
            l.pending.clone(),
            l.recent.clone(),
            l.recent_order.clone(),
            l.learned_signatures.clone(),
            l.ticks,
            (
                l.vm.pc,
                l.vm.reg,
                l.vm.instr_count,
                l.vm.last_error.clone(),
                l.vm.output.clone(),
                l.vm.program.clone(),
                l.vm.call_stack.clone(),
                l.vm.call_depth,
            ),
        )
    };
    let before = snapshot(&l);
    for _ in 0..100 {
        assert_eq!(l.check_anomaly(&[9, 9, 9]), 6.0);
        assert_eq!(l.check_anomaly(&[1, 2]), 1.0);
    }
    assert_eq!(snapshot(&l), before);
    let mut fresh = Learner::new();
    fresh.vm_mut().load_skills(before.0.as_slice()).unwrap();
    assert_eq!(fresh.check_anomaly(&[9, 9, 9]), 6.0);
    assert_eq!(fresh.generate(&[9, 9, 9], true).0, [9; 3]);
    assert_eq!(fresh.skills()[0].uses, 1);
}

#[test]
fn equal_cost_ties_survive_index_threshold_and_reload() {
    let target = [7, 7, 7];
    let expected = (vec![Instr::Call("a".into(), vec![7]), Instr::Ret], 1);
    for reverse in [false, true] {
        let mut l = Learner::new();
        let mut shapes = [
            ("z", Constant { len: 3 }),
            (
                "a",
                Template(vec![Slot::Fixed(7), Slot::Var, Slot::Fixed(7)]),
            ),
        ];
        if reverse {
            shapes.reverse();
        }
        for (name, shape) in shapes {
            add(&mut l, name, shape);
        }
        assert_eq!(compose(l.vm.subroutines(), &target), expected);
        for i in 0..254 {
            add(&mut l, &format!("f{i}"), Constant { len: 4 });
        }
        assert_eq!(compose(l.vm.subroutines(), &target), expected);
        let mut bytes = Vec::new();
        l.vm.save_skills(&mut bytes).unwrap();
        let mut vm = VM::new();
        vm.load_skills(bytes.as_slice()).unwrap();
        assert_eq!(compose(vm.subroutines(), &target), expected);
    }
}

// Independent exhaustive search. Each bit enables one fixture. No production
// matcher, cost constants, index, memoization or pruning.
fn oracle(t: &[Token], mask: u8) -> u64 {
    if t.is_empty() {
        return 0;
    }
    let mut best = 2 + oracle(&t[1..], mask);
    let alternatives = [
        (2, t.len() >= 2 && t[0] == t[1]),
        (2, t.starts_with(&[0, 1])),
        (3, t.len() >= 3 && t[0] == 1 && t[2] == 0),
        (4, t.len() >= 4 && t[..2] == t[2..4]),
        (3, t.len() >= 3),
        (2, t.len() >= 2 && t[0] == 0),
    ];
    for (i, (n, valid)) in alternatives.into_iter().enumerate() {
        if valid && mask & (1 << i) != 0 {
            best = best.min(1 + oracle(&t[n..], mask));
        }
    }
    best
}

#[test]
fn exhaustive_binary_compositions() {
    let shapes = [
        Constant { len: 2 },
        Arithmetic { delta: 1, len: 2 },
        Template(vec![Slot::Fixed(1), Slot::Var, Slot::Fixed(0)]),
        Repeat {
            unit_len: 2,
            count: 2,
        },
        Repeat {
            unit_len: 3,
            count: 1,
        },
        Template(vec![Slot::Fixed(0), Slot::Var]),
    ];
    let mut comparisons = 0;
    for mask in 0..64 {
        let mut l = Learner::new();
        for (i, shape) in shapes.iter().enumerate() {
            if mask & (1 << i) != 0 {
                add(&mut l, &i.to_string(), shape.clone());
            }
        }
        for n in 0..=6 {
            for bits in 0..(1u32 << n) {
                let t: Vec<_> = (0..n).map(|i| (bits >> i) & 1).collect();
                let optimum = oracle(&t, mask);
                let mut first = None;
                for indexed in [false, true] {
                    let (program, cost) = compose_with_index(l.vm.subroutines(), &t, indexed);
                    assert_eq!(cost, optimum, "mask {mask}, target {t:?}");
                    assert_eq!(program.len() as u64, cost + 1);
                    assert_eq!(program.last(), Some(&Instr::Ret));
                    assert_eq!(&program, first.get_or_insert_with(|| program.clone()));
                    l.vm.reset();
                    l.vm.load_program(program);
                    l.vm.run();
                    assert_eq!(l.vm.last_error(), None);
                    assert_eq!(l.vm.output(), t);
                    comparisons += 1;
                }
            }
        }
    }
    assert_eq!(comparisons, 16256);
}

#[test]
fn body_cost_and_execution_are_distinct() {
    let p = Pattern::Repeat {
        unit: vec![1, 2],
        count: 2,
    };
    assert_eq!(p.complexity(), 8);
    assert_eq!(p.shape().instruction_count(), 9);
    let mut l = Learner::new();
    add(&mut l, "pair", p.shape());
    let target = p.generate();
    assert_eq!(l.generate(&target, false).1, 8);
    assert_eq!(l.vm.instruction_count(), 9);
    assert_eq!(l.generate(&target, true).1, 1);
    assert_eq!(l.vm.instruction_count(), 11);
}

#[test]
fn equal_cost_paths_prefer_earliest_last_step() {
    let mut l = Learner::new();
    add(&mut l, "pair", Constant { len: 2 });
    for indexed in [true, false] {
        assert_eq!(
            compose_with_index(l.vm.subroutines(), &[5, 5, 5], indexed),
            (
                vec![
                    Instr::Load(5),
                    Instr::Output,
                    Instr::Call("pair".into(), vec![5]),
                    Instr::Ret
                ],
                3
            )
        );
    }
}
