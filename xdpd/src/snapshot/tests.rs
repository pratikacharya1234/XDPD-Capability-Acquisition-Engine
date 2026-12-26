use super::*;
use crate::{Instr, Learner, Pattern, Slot, MAX_SPAN};
use PatternShape::*;

const VALID: &str = "XDPD_SKILLS_V1\na\tconst:3\t11\t7\tconst:x3\n";

fn library() -> VM {
    let mut vm = VM::new();
    assert_eq!(vm.load_skills(VALID.as_bytes()).unwrap(), 1);
    vm
}

struct Fault {
    remaining: usize,
}
impl Write for Fault {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.remaining == 0 {
            return Err(Error::other("disk full"));
        }
        let n = b.len().min(self.remaining).min(3);
        self.remaining -= n;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Err(Error::other("flush failed"))
    }
}

#[test]
fn short_write_and_flush_errors_propagate() {
    for (remaining, reason) in [(20, "disk full"), (usize::MAX, "flush failed")] {
        assert_eq!(
            library()
                .save_skills(Fault { remaining })
                .unwrap_err()
                .to_string(),
            reason
        );
    }
}

#[test]
fn invalid_destinations_and_devices() {
    let vm = library();
    for path in ["", ".", "Cargo.toml/child"] {
        assert!(vm.save_skills_to_file(path).is_err());
    }
    #[cfg(target_os = "linux")]
    if Path::new("/dev/full").exists() {
        assert!(vm.save_skills_to_file("/dev/full").is_err());
        assert!(vm
            .save_skills(BufWriter::new(
                File::options().write(true).open("/dev/full").unwrap()
            ))
            .is_err());
    }
}

#[test]
fn replacement_boundaries_and_restoration() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("xdpd-boundary-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let path = dir.join("library");
    fs::write(&path, VALID)?;
    let mut vm = library();
    let err = replace(
        &path,
        |f| {
            f.write_all(b"partial")?;
            Err(Error::new(ErrorKind::PermissionDenied, "injected"))
        },
        sync_directory,
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::PermissionDenied);
    vm.subroutines.get_mut("a").unwrap().signature.push('\n');
    assert!(vm.save_skills_to_file(&path).is_err());
    assert_eq!(fs::read_to_string(&path)?, VALID);
    assert_eq!(fs::read_dir(&dir)?.count(), 1);

    let mut learner = Learner::new();
    learner.load_from_file(&path)?;
    let replacement = "XDPD_SKILLS_V2\na\ttmpl:F7,V,R-1|3\t17\t9\twider\n";
    let err = replace(
        &path,
        |f| f.write_all(replacement.as_bytes()),
        |_| Err(Error::other("injected")),
    )
    .unwrap_err();
    assert!(err.to_string().contains("snapshot replaced"));
    learner.load_from_file(&path)?;
    assert!(!learner.learned_signatures.contains("const:x3"));
    assert!(learner.learned_signatures.contains("wider"));
    learner.save_to_file(&path)?;
    let mut fresh = Learner::new();
    fresh.load_from_file(&path)?;
    let skill = fresh.skills()[0];
    assert_eq!(
        (skill.name.as_str(), skill.strength, skill.uses),
        ("a", 17, 9)
    );
    assert_eq!(
        fresh.generate(&[7, 4, 12, 11, 10], true),
        (vec![7, 4, 12, 11, 10], 1)
    );
    assert!(fresh.vm().last_error().is_none());
    fs::remove_file(path)?;
    fs::remove_dir(dir)
}

#[test]
fn malformed_snapshots_never_partially_merge() {
    let mut vm = library();
    let prefix = "XDPD_SKILLS_V2\nb\tconst:4\t10\t0\t\n";
    for tail in [
        "broken\n",
        "\n",
        "x\tconst:1\t1\t0\n",
        "x\tconst:1\t1\t0\ts",
        "b\tconst:1\t1\t0\ts\n",
        "x\tconst:2\t101\t0\ts\n",
        "x\tconst:1\t0\t-1\ts\n",
        "x\tconst:2\t1\t0\ts\textra\n",
        "\tconst:2\t1\t0\ts\n",
    ] {
        assert_eq!(
            vm.load_skills(format!("{prefix}{tail}").as_bytes())
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidData
        );
        assert_eq!(vm.skill_count(), 1);
    }
    for shape in [
        "const:0",
        "arith:1:1",
        "const:1048577",
        "repeat:0:3",
        "tmpl:R1|0",
        "const:3:4",
        "repeat:18446744073709551615:3",
        "arith:2147483648:2",
        "tmpl:F4294967296",
    ] {
        assert!(vm
            .load_skills(format!("{prefix}x\t{shape}\t1\t0\ts\n").as_bytes())
            .is_err());
    }
    for bad in [
        "",
        "XDPD_SKILLS_V3\n",
        "XDPD_SKILLS_V1\nx\ttmpl:V\t1\t0\ts\n",
    ] {
        assert!(vm.load_skills(bad.as_bytes()).is_err());
    }
    assert!(vm.load_skills(io::repeat(b'x')).is_err());
    assert_eq!(vm.skill_count(), 1);
    assert_eq!(
        vm.load_skills(prefix.replace('\n', "\r\n").as_bytes())
            .unwrap(),
        1
    );
}

#[test]
fn invalid_shapes_never_match_or_expand() {
    for shape in [
        Constant { len: 0 },
        Arithmetic { delta: 1, len: 1 },
        Repeat {
            unit_len: 0,
            count: 1,
        },
        Repeat {
            unit_len: usize::MAX,
            count: 2,
        },
        Template(vec![]),
        Template(vec![Slot::Run { delta: 0, len: 0 }, Slot::Var]),
        Template(vec![
            Slot::Run {
                delta: 0,
                len: usize::MAX,
            },
            Slot::Var,
        ]),
    ] {
        assert_eq!(shape.matches(&[]), None);
        assert_eq!(shape.matches(&[1]), None);
        assert_eq!(shape.instruction_count(), 0);
        assert!(shape.to_instructions(&[1]).is_empty());
    }
    let p = Pattern::Repeat {
        unit: vec![1, 2],
        count: usize::MAX,
    };
    assert!(p.generate().is_empty());
    assert!(p.to_instructions().is_empty());
    assert_eq!(p.complexity(), usize::MAX);
}

#[test]
fn invalid_operands_stop_without_reinforcement() {
    for shape in [
        Constant { len: 3 },
        Arithmetic { delta: 1, len: 2 },
        Repeat {
            unit_len: 2,
            count: 2,
        },
        Template(vec![Slot::Var, Slot::Run { delta: 1, len: 2 }]),
    ] {
        for params in [vec![], vec![1, 2, 3]] {
            assert!(shape.try_to_instructions(&params).is_err());
            assert!(shape.to_instructions(&params).is_empty());
            let mut vm = VM::new();
            vm.add_skill(Skill::new("s".into(), shape.clone()));
            vm.load_program(vec![Instr::Call("s".into(), params), Instr::Output]);
            vm.run();
            assert!(vm.last_error().is_some());
            assert!(vm.output().is_empty());
            assert_eq!((vm.skills()[0].uses, vm.skills()[0].strength), (0, 10));
        }
    }
    for len in [0, MAX_SPAN + 1, usize::MAX] {
        let mut vm = VM::new();
        vm.load_program(vec![Instr::Seq(0, 1, len)]);
        vm.run();
        assert!(vm.last_error().is_some());
        assert!(vm.output().is_empty());
    }
}

#[test]
fn rename_failure_cleans_only_owned_temporary_file() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("xdpd-rename-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let path = dir.join("library");
    let other = dir.join(".xdpd-other.tmp");
    fs::write(&other, b"keep")?;
    let result = replace(
        &path,
        |f| {
            f.write_all(VALID.as_bytes())?;
            // A directory appeared after the initial metadata check.
            fs::create_dir(&path)
        },
        sync_directory,
    );
    assert!(result.is_err());
    assert!(path.is_dir());
    assert_eq!(fs::read(&other)?, b"keep");
    assert_eq!(fs::read_dir(&dir)?.count(), 2);
    fs::remove_file(other)?;
    fs::remove_dir(path)?;
    fs::remove_dir(dir)
}

#[test]
fn malformed_manual_skill_cannot_break_composition() {
    let mut learner = Learner::new();
    let mut skill = Skill::new(
        "invalid".into(),
        Repeat {
            unit_len: usize::MAX,
            count: 2,
        },
    );
    skill.strength = i32::MIN;
    learner.vm_mut().add_skill(skill);
    assert_eq!(learner.skills()[0].strength, i32::MIN);
    assert_eq!(learner.generate(&[1, 2, 3], true).0, [1, 2, 3]);
    assert!(learner.vm().save_skills(Vec::new()).is_err());
    learner.decay();
    assert_eq!(learner.skill_count(), 0);
}
