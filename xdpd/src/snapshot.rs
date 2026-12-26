use super::{PatternShape, Skill, SKILLS_FORMAT_ACCEPTED, SKILLS_FORMAT_VERSION, STRENGTH_MAX, VM};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Error, ErrorKind, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

const MAX_BYTES: usize = 16 << 20;
const MAX_SKILLS: usize = 65536;

fn invalid(message: &str) -> Error {
    Error::new(ErrorKind::InvalidData, message)
}

impl VM {
    /// Write a V2 library and flush. A failed stream may contain a prefix.
    pub fn save_skills<W: Write>(&self, mut w: W) -> io::Result<()> {
        if self.subroutines.len() > MAX_SKILLS {
            return Err(invalid("too many skills"));
        }
        writeln!(w, "{SKILLS_FORMAT_VERSION}")?;
        let mut size = SKILLS_FORMAT_VERSION.len() + 1;
        for (key, skill) in &self.subroutines {
            if key != &skill.name
                || key.is_empty()
                || skill.shape.span_len() == 0
                || !(0..=STRENGTH_MAX).contains(&skill.strength)
                || [key, &skill.signature]
                    .iter()
                    .any(|s| s.contains(['\r', '\n', '\t']))
            {
                return Err(invalid("invalid skill or identifier"));
            }
            if key.len() + skill.signature.len() > MAX_BYTES {
                return Err(invalid("oversized fields"));
            }
            let line = skill.encode_line();
            size += line.len() + 1;
            if size > MAX_BYTES {
                return Err(invalid("snapshot exceeds 16 MiB"));
            }
            writeln!(w, "{line}")?;
        }
        w.flush()
    }

    /// Replace a regular file using a synchronized sibling. A directory sync
    /// failure after rename explicitly says "snapshot replaced" in the error.
    pub fn save_skills_to_file(&self, path: impl AsRef<Path>) -> io::Result<()> {
        replace(
            path.as_ref(),
            |file| self.save_skills(BufWriter::new(file)),
            sync_directory,
        )
    }

    /// Strict V1/V2 merge. No changes on any parse or read error.
    pub fn load_skills<R: Read>(&mut self, r: R) -> io::Result<usize> {
        let mut text = String::new();
        r.take(MAX_BYTES as u64 + 1).read_to_string(&mut text)?;
        if text.len() > MAX_BYTES || !text.ends_with('\n') {
            return Err(invalid("oversized or unterminated snapshot"));
        }
        let mut lines = text.lines();
        let version = lines
            .next()
            .filter(|v| SKILLS_FORMAT_ACCEPTED.contains(v))
            .ok_or_else(|| invalid("unrecognized skills file format"))?;
        let mut staged = HashMap::new();
        for (i, line) in lines.enumerate() {
            if i >= MAX_SKILLS {
                return Err(invalid("too many skills"));
            }
            let bad = || invalid(&format!("invalid or duplicate skill on line {}", i + 2));
            let skill = Skill::decode_line(line).ok_or_else(bad)?;
            if version == "XDPD_SKILLS_V1" && matches!(skill.shape, PatternShape::Template(_)) {
                return Err(bad());
            }
            if staged.insert(skill.name.clone(), skill).is_some() {
                return Err(bad());
            }
        }
        let count = staged.len();
        self.subroutines.extend(staged);
        Ok(count)
    }
}

fn sync_directory(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

fn replace(
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
    sync: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if path.file_name().is_none() {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "expected snapshot filename",
        ));
    }
    match path.symlink_metadata() {
        Ok(m) if !m.is_file() => {
            return Err(Error::new(ErrorKind::InvalidInput, "expected regular file"))
        }
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => (),
    }
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    for _ in 0..128 {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let tmp = dir.join(format!(".xdpd-{}-{id}.tmp", std::process::id()));
        if tmp.file_name() == path.file_name() {
            continue;
        }
        let mut file = match options.open(&tmp) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            result => result?,
        };
        let result = write(&mut file).and_then(|()| file.sync_all());
        drop(file);
        if let Err(e) = result.and_then(|()| fs::rename(&tmp, path)) {
            if let Err(cleanup) = fs::remove_file(&tmp) {
                return Err(Error::new(
                    e.kind(),
                    format!("{e}; temporary cleanup failed: {cleanup}"),
                ));
            }
            return Err(e);
        }
        return sync(dir).map_err(|e| {
            Error::new(
                e.kind(),
                format!("snapshot replaced, directory sync failed: {e}"),
            )
        });
    }
    Err(Error::new(
        ErrorKind::AlreadyExists,
        "no free snapshot temporary name",
    ))
}

#[cfg(test)]
mod tests;
