//! What a record says of a file besides its fingerprints: a number by its
//! path alone, among theirs. Each kind is made under a key of its own, so
//! that a version that keeps no such thing reads past it as it does past a
//! link's.

/// The upper bits of each kind.
const PROGRAM: u64 = 0x00ec_5ec5;
const TWICE: u64 = 0x0071_3e52;
const BELOW: u32 = 40;

/// That the file `rel` is a program, as its executable bit says, whatever is
/// in it.
pub(super) fn program(rel: &str) -> u64 {
    mark(PROGRAM, "Project Transfer baseline: a program", rel)
}

/// That the file `rel` is on record by two times, as one of the two disks
/// can't hold the one that the other has it by.
pub(in crate::transfer) fn twice(rel: &str) -> u64 {
    mark(TWICE, "Project Transfer baseline: two times", rel)
}

fn mark(kind: u64, key: &str, rel: &str) -> u64 {
    let mut h = blake3::Hasher::new_derive_key(key);
    h.update(rel.as_bytes());
    let mut first = [0u8; 8];
    first.copy_from_slice(&h.finalize().as_bytes()[..8]);
    kind << BELOW | u64::from_le_bytes(first) >> (u64::BITS - BELOW)
}

/// Whether `print` is such a number and no fingerprint. One in millions of
/// those looks like one, which costs a count one file.
pub(in crate::transfer) fn is_mark(print: u64) -> bool {
    [PROGRAM, TWICE].contains(&(print >> BELOW))
}

/// How many files and links a record with these numbers is of.
pub(super) fn files(all: impl Iterator<Item = u64> + Clone) -> usize {
    let twice = all.clone().filter(|p| p >> BELOW == TWICE).count();
    let prints = all.filter(|p| !is_mark(*p)).count();
    prints.saturating_sub(twice)
}
