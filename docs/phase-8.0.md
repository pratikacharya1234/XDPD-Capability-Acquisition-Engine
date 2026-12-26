# Phase 8.0 verification and compatibility

Baseline `fb5b9c2` passed 55 tests. On Linux the revised suite passed all
55 existing cases and eight new tests. The malformed-template test now
requires InvalidData in addition to checking that nothing was installed.
The suite exercises short writes, flush failure, Linux /dev/full, invalid
destinations, injected interruption, cleanup, failed rename, directory sync
failure, V1/V2 restoration and exact reconstruction with unseen parameters.
No power-loss testing was performed.

## Save contract

- VM::save_skills writes V2 and flushes. On error discard the stream, which
  may already contain a prefix. Callers own any further storage synchronization.
- For file saves use a trusted, stable directory and coordinate writers.
  A regular file or absent destination is required. Symlinks and special files
  are rejected. Creation is exclusive with up to 128 sibling names and Unix
  mode 0600 subject to umask. Replacement changes the inode and does not copy
  permissions, ACLs or hard links. Directory permissions govern replacement.
- Serialization, flush and file sync precede rename. Failure before replacement
  leaves an existing library intact on filesystems with atomic rename. Cleanup
  errors are reported. A process crash can leave an orphan temporary file.
- Unix also syncs the parent after rename. An error containing
  `snapshot replaced, directory sync failed` means the new file is visible
  and durability is uncertain. Inspect before retrying. Other targets skip
  directory sync. Rename semantics depend on the filesystem and OS.
  There is no universal crash-durability guarantee or writer lock.

## Reading and migration

Valid writer-produced V1 and V2 files within limits need no conversion.
Use LF or CRLF including a terminal newline, five tab-separated fields per
skill, a nonempty unique name, strength 0–100 and u32 uses. An empty signature
is allowed. No embedded delimiters. Templates require V2. Restore a known good
copy if a formerly tolerated file fails. There is no automatic salvage.
These formats lack a checksum and count, so losing whole trailing records or
altering a value to another valid value can go undetected.

Limits per snapshot are 16 MiB and 65,536 skills. Loading stages the complete
file before merging by name. A successful merge overwrites matching names and
keeps unrelated entries. Reader errors leave the library unchanged.
Memory also includes decoded slots and the existing library. These limits
do not bound total process memory or accumulated output across many calls.

Learner::load_from_file restores names, shapes (including fixed values,
run deltas and slot order), strengths, uses and signatures. It removes
displaced signature markers and reindexes active skills. Names derive from
signatures, with no next-ID counter. Calls bind parameters at runtime.
This is a skill library. Use a fresh learner for replacement and supply its
configuration separately. Thresholds, window frequencies, recent alignments,
pending input, suppression history, decay ticks and VM execution state
are absent. Existing working state remains local on merge. Future acquisition
can therefore differ after restart.

## Public inputs

A single expansion or observation is limited to 1,048,576 tokens.
Lengths must be positive, arithmetic shapes require at least two tokens,
and repeat products and slot sums must fit. Invalid shapes report zero span
and instruction count and never match. Oversized observations are ignored.
Pattern generation and legacy compilation return empty vectors for invalid
inputs. Prefer PatternShape::try_to_instructions for an explicit Result.
Parameters are positional, with one per variable or run, none for fixed
slots, one per repeat unit element and one per constant or arithmetic shape.
There is no separate parameter-index opcode. Seq still wraps token arithmetic.

VM calls reject bad arity or shapes before reinforcement. Invalid Seq lengths
also stop execution. Inspect last_error and discard any partial output,
then reset before reuse. Public mutable tables can still hold invalid skills.
Validation occurs at use and serialization boundaries.

## Deferred Phase 8.1 evidence

On a fresh learner install one constant length-three skill named a.
For [1,2], generate with learning disabled then enabled reports 5 and 4
respectively. check_anomaly returns 1.25 despite no match. Scoring [9,9,9]
then increments uses from 0 to 1. Both reproduced after Phase 8.0.

First specify one program cost convention including the treatment of Ret.
Test empty, unmatched, partial and full matches with and without a library.
Then compute anomaly scores without executing reinforcing calls and assert
unchanged counters, strengths and VM state across repeated scoring.
