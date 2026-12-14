//! What the app needs of a processor, and whether this one has it. Graviola,
//! its crypto, is written for instructions that processors still in use can
//! lack. The app looks as it opens. The installer, which includes this file
//! (xtask/src/processor.rs), looks before it builds, or an update could
//! replace a copy that works with one that can't open. So this file uses
//! nothing but std and graviola, which both have.

pub(super) const HEADLINE: &str =
    "This version of Project Transfer can't run on this computer's processor";

/// What it needs, and what to do where it may only seem to be missing.
#[cfg(target_arch = "x86_64")]
pub(super) const DETAIL: &str = "Its encryption needs AES, PCLMULQDQ, BMI1, ADX, AVX and AVX2. \
     In a virtual machine, choose the host's own processor type.";
#[cfg(target_arch = "aarch64")]
pub(super) const DETAIL: &str = "Its encryption needs NEON, AES, PMULL and SHA-2. In a virtual \
     machine, choose the host's own processor type.";
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
pub(super) const DETAIL: &str = "It needs a 64-bit system on an Intel, AMD or ARM processor.";

/// Graviola's own check, so it stays right when a newer one needs more.
pub(super) fn met() -> bool {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    return graviola::util::is_cpu_supported();
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    false
}
