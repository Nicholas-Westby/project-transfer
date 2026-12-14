use super::keys::tests::mixed;
use super::*;

pub(crate) use super::keys::tests::halves;

/// What a version of the app from before protocol 6 left in its identity
/// folder.
pub(crate) const OLDER_CERT: &[u8] = include_bytes!("identity/testdata/older-cert.der");
pub(crate) const OLDER_KEY: &[u8] = include_bytes!("identity/testdata/older-key.der");

#[test]
fn identity_is_stable_across_reload() {
    let dir = tempfile::tempdir().unwrap();
    let a = Identity::load_or_create(&dir.path().join("identity")).unwrap();
    let b = Identity::load_or_create(&dir.path().join("identity")).unwrap();
    assert_eq!(a.public(), b.public());
    assert!(signed(a.public(), b"x", &b.sign(b"x").unwrap()));
    assert_eq!(a.fingerprint(), b.fingerprint());
    assert_eq!(a.fingerprint().len(), 96);
    assert!(!is_older(&a.fingerprint()));
}

#[cfg(unix)]
#[test]
fn private_key_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    Identity::load_or_create(dir.path()).unwrap();
    let mode = std::fs::metadata(dir.path().join(FILE))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

/// That version, put back, goes on as before, and so does this one after it.
#[test]
fn an_older_versions_identity_is_replaced_and_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (cert, key) = (dir.path().join("cert.der"), dir.path().join("key.der"));
    std::fs::write(&cert, OLDER_CERT).unwrap();
    std::fs::write(&key, OLDER_KEY).unwrap();
    let id = Identity::load_or_create(dir.path()).unwrap();
    assert!(signed(id.public(), b"x", &id.sign(b"x").unwrap()));
    assert_eq!(std::fs::read(&cert).unwrap(), OLDER_CERT);
    assert_eq!(std::fs::read(&key).unwrap(), OLDER_KEY);
    let again = Identity::load_or_create(dir.path()).unwrap();
    assert_eq!(again.fingerprint(), id.fingerprint());
    // As that version stored it on the computers it was paired with.
    let stored = hex(&Sha256::digest(OLDER_CERT));
    assert!(is_older(&stored));
    assert_ne!(fingerprint_of(OLDER_CERT), stored);
}

#[test]
fn damaged_keys_are_reported_and_never_replaced() {
    let dir = tempfile::tempdir().unwrap();
    Identity::load_or_create(dir.path()).unwrap();
    let path = dir.path().join(FILE);
    let whole = std::fs::read(&path).unwrap();
    for left in [&whole[..50], b""] {
        std::fs::write(&path, left).unwrap();
        let e = Identity::load_or_create(dir.path()).err().unwrap();
        let e = format!("{e:#}");
        assert!(e.contains(FILE) && e.contains("is damaged"), "{e}");
        assert!(e.contains("pair every computer again"), "{e}");
        assert_eq!(std::fs::read(&path).unwrap(), left);
    }
}

/// Were either of them of one key alone, someone who broke that one could
/// put the other in its place later.
#[test]
fn the_fingerprint_and_the_code_are_of_both_keys() {
    let (a, b) = (Keys::generate().unwrap(), Keys::generate().unwrap());
    let (ml_dsa_only, p384_only) = (mixed(&a, &b), mixed(&b, &a));
    let [real, ml_dsa_only, p384_only] =
        [a, ml_dsa_only, p384_only].map(|keys| Identity::of(keys).fingerprint());
    let code = |fingerprint: &str| pairing_code(fingerprint, "other", &NA, &NB);
    for half in [&ml_dsa_only, &p384_only] {
        assert_ne!(&real, half);
        assert_ne!(code(&real), code(half));
    }
    assert_ne!(ml_dsa_only, p384_only);
}

const NA: [u8; 2] = [1, 2];
const NB: [u8; 2] = [3, 4];

#[test]
fn pairing_code_is_order_independent_in_the_fingerprints() {
    assert_eq!(
        pairing_code("aa", "bb", &NA, &NB),
        pairing_code("bb", "aa", &NA, &NB)
    );
}

#[test]
fn nonces_keep_their_roles() {
    assert_ne!(
        pairing_code("aa", "bb", &NA, &NB),
        pairing_code("aa", "bb", &NB, &NA)
    );
}

#[test]
fn different_peers_or_nonces_get_different_codes() {
    let code = pairing_code("aa", "bb", &NA, &NB);
    assert_ne!(code, pairing_code("aa", "cc", &NA, &NB));
    assert_ne!(code, pairing_code("aa", "bb", &NA, &[3, 5]));
}

#[test]
fn pairing_code_follows_the_documented_input() {
    let digest = Sha256::digest(b"aa\nbb\n0102\n0304");
    let n = u64::from_be_bytes(digest[..8].try_into().unwrap()) % 1_000_000;
    let six = format!("{n:06}");
    assert_eq!(
        pairing_code("bb", "aa", &NA, &NB),
        format!("{} {}", &six[..3], &six[3..])
    );
}

#[test]
fn pairing_code_format() {
    let c = pairing_code("aa", "bb", &NA, &NB);
    assert_eq!(c.len(), 7);
    assert_eq!(c.as_bytes()[3], b' ');
    assert!(c.chars().filter(|c| *c != ' ').all(|c| c.is_ascii_digit()));
}

#[test]
fn hex_round_trips_and_checks_length() {
    let n = nonce();
    assert_eq!(unhex(&hex(&n), NONCE_LEN).unwrap(), n.to_vec());
    assert_eq!(unhex("0102", 3), None);
    assert_eq!(unhex("zz", 1), None);
    assert_ne!(nonce(), n);
}

#[test]
fn fingerprint_is_lowercase_sha384_hex() {
    assert_eq!(
        fingerprint_of(b""),
        "38b060a751ac96384cd9327eb1b1e36a21fdb71114be0743\
         4c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b"
    );
}
