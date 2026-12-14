use super::*;

// RFC 10073, appendix E, "id-MLDSA65-ECDSA-P384-SHA512": "sk_pkcs8", the
// public key as its certificate holds it, and "s", which signs MESSAGE.
const PRIVATE_KEY: &[u8] = include_bytes!("testdata/rfc10073-private.der");
const PUBLIC_KEY: &[u8] = include_bytes!("testdata/rfc10073-public.der");
const SIGNATURE: &[u8] = include_bytes!("testdata/rfc10073-signature.bin");
const MESSAGE: &[u8] = b"The quick brown fox jumps over the lazy dog.";

/// What someone has who got hold of one key of each of two computers.
pub(crate) fn mixed(ml_dsa: &Keys, p384: &Keys) -> Keys {
    let (ml_dsa, p384) = (ml_dsa.to_der(), p384.to_der());
    let after_seed = PRIVATE.len() + 32;
    Keys::from_der(&[&ml_dsa[..after_seed], &p384[after_seed..]].concat()).unwrap()
}

/// Both signatures in `signature`, ML-DSA's first.
pub(crate) fn halves(signature: &[u8]) -> (&[u8], &[u8]) {
    signature.split_at(ML_DSA_SIGNATURE)
}

#[test]
fn the_rfcs_signature_checks_out() {
    assert!(signed(PUBLIC_KEY, MESSAGE, SIGNATURE));
    assert!(!signed(PUBLIC_KEY, b"Another message.", SIGNATURE));
}

#[test]
fn keys_are_read_shown_and_written_as_the_rfc_has_them() {
    let keys = Keys::from_der(PRIVATE_KEY).unwrap();
    assert_eq!(keys.public(), PUBLIC_KEY);
    assert_eq!(keys.to_der(), PRIVATE_KEY);
    assert!(signed(PUBLIC_KEY, MESSAGE, &keys.sign(MESSAGE).unwrap()));
}

#[test]
fn new_keys_sign_share_nothing_and_outlive_being_written_down() {
    let (a, b) = (Keys::generate().unwrap(), Keys::generate().unwrap());
    let signature = a.sign(MESSAGE).unwrap();
    assert!(signed(&a.public(), MESSAGE, &signature));
    assert!(!signed(&b.public(), MESSAGE, &signature));
    let (ours, theirs) = (a.public(), b.public());
    let at = PUBLIC.len() + ML_DSA_PUBLIC;
    assert_ne!(ours[..at], theirs[..at]);
    assert_ne!(ours[at..], theirs[at..]);
    let again = Keys::from_der(&a.to_der()).unwrap();
    assert_eq!(again.public(), ours);
    assert!(signed(&ours, MESSAGE, &again.sign(MESSAGE).unwrap()));
}

/// The point of having two: whoever breaks one of them still can't pass.
#[test]
fn both_signatures_have_to_be_there_and_right() {
    let (real, thief) = (Keys::generate().unwrap(), Keys::generate().unwrap());
    let public = real.public();
    let right = real.sign(MESSAGE).unwrap();
    let wrong = thief.sign(MESSAGE).unwrap();
    let other = real.sign(b"Another message.").unwrap();
    let ((ml_dsa, p384), (ml_dsa_thief, p384_thief)) = (halves(&right), halves(&wrong));
    let (ml_dsa_other, p384_other) = halves(&other);
    assert!(signed(&public, MESSAGE, &[ml_dsa, p384].concat()));
    let nothing = vec![0; ML_DSA_SIGNATURE];
    for (what, first, second) in [
        ("no ML-DSA signature", &[][..], p384),
        ("no P-384 signature", ml_dsa, &[]),
        ("neither", &[], &[]),
        ("zeros for ML-DSA's", &nothing, p384),
        ("zeros for P-384's", ml_dsa, &nothing[..p384.len()]),
        ("another key's ML-DSA signature", ml_dsa_thief, p384),
        ("another key's P-384 signature", ml_dsa, p384_thief),
        ("ML-DSA's of another message", ml_dsa_other, p384),
        ("P-384's of another message", ml_dsa, p384_other),
        ("P-384's first", p384, ml_dsa),
        ("ML-DSA's twice", ml_dsa, ml_dsa),
        ("P-384's twice", p384, p384),
    ] {
        let signature = [first, second].concat();
        assert!(!signed(&public, MESSAGE, &signature), "{what}");
    }
    let longer = [&right[..], &[0]].concat();
    assert!(!signed(&public, MESSAGE, &longer), "a byte too many");
    for at in [0, 2000, ML_DSA_SIGNATURE - 1, ML_DSA_SIGNATURE + 40] {
        let mut signature = right.clone();
        signature[at] ^= 1;
        assert!(!signed(&public, MESSAGE, &signature), "byte {at} changed");
    }
}

#[test]
fn a_public_key_counts_only_with_both_of_its_own() {
    let (a, b) = (Keys::generate().unwrap(), Keys::generate().unwrap());
    let mut as_one = Vec::new();
    for (mine, other) in [(&a, &b), (&b, &a)] {
        // Someone with a stolen key of each kind is neither computer.
        let half = mixed(mine, other);
        let signature = half.sign(MESSAGE).unwrap();
        assert!(signed(&half.public(), MESSAGE, &signature));
        for whole in [mine, other] {
            assert!(!signed(&whole.public(), MESSAGE, &signature));
            let by_whole = whole.sign(MESSAGE).unwrap();
            assert!(!signed(&half.public(), MESSAGE, &by_whole));
        }
        as_one.push(half.public());
    }
    assert_ne!(as_one[0], as_one[1]);
}

#[test]
fn a_public_key_of_any_other_make_is_refused() {
    let keys = Keys::generate().unwrap();
    let (public, signature) = (keys.public(), keys.sign(MESSAGE).unwrap());
    let changed = |at: usize| {
        let mut other = public.clone();
        other[at] ^= 1;
        other
    };
    for (what, other) in [
        ("nothing", Vec::new()),
        // 1.3.6.1.5.5.7.6.47, the next algorithm in the RFC.
        ("another algorithm", changed(15)),
        ("another ML-DSA key", changed(100)),
        ("a point not on the curve", changed(public.len() - 1)),
        ("a compressed point", changed(PUBLIC.len() + ML_DSA_PUBLIC)),
        (
            "no P-384 key",
            public[..PUBLIC.len() + ML_DSA_PUBLIC].into(),
        ),
        ("a byte missing", public[..public.len() - 1].into()),
        ("a byte too many", [&public[..], &[0]].concat()),
        (
            "a certificate",
            include_bytes!("testdata/older-cert.der").into(),
        ),
    ] {
        assert!(!signed(&other, MESSAGE, &signature), "{what}");
    }
}

/// Neither key's signature of the bare message stands in for one made as
/// half of the pair.
#[test]
fn a_signature_made_by_one_key_alone_is_no_half_of_the_pair() {
    let keys = Keys::generate().unwrap();
    let right = keys.sign(MESSAGE).unwrap();
    let (ml_dsa, p384) = halves(&right);
    let mut room = [0u8; 128];
    let alone = keys.p384.sign_asn1::<Sha384>(&[MESSAGE], &mut room);
    let signature = [ml_dsa, alone.unwrap()].concat();
    assert!(!signed(&keys.public(), MESSAGE, &signature), "P-384");
    let key = keys.ml_dsa.expanded_key();
    for (what, message, context) in [
        ("the bare message", MESSAGE, &b""[..]),
        ("what both sign, without the context", &bound(MESSAGE), b""),
        ("the bare message in the context", MESSAGE, LABEL),
    ] {
        let alone = key.sign_deterministic(message, context).unwrap();
        let signature = [&alone.encode()[..], p384].concat();
        assert!(!signed(&keys.public(), MESSAGE, &signature), "{what}");
    }
}

#[test]
fn only_private_keys_of_this_make_are_read() {
    let der = Keys::generate().unwrap().to_der();
    let changed = |at: usize, to: u8| {
        let mut other = der.clone();
        other[at] = to;
        other
    };
    let number = PRIVATE.len() + 32 + P384_BEFORE.len();
    let mut none = der.clone();
    none[number..number + 48].fill(0);
    let mut past_the_last = der.clone();
    past_the_last[number..number + 48].fill(0xff);
    for (what, other) in [
        ("nothing", Vec::new()),
        ("another algorithm", changed(16, 0x2f)),
        ("another curve", changed(der.len() - 1, 0x23)),
        ("cut short", der[..der.len() - 1].into()),
        ("a byte too many", [&der[..], &[0]].concat()),
        ("zero for P-384", none),
        ("a number P-384 doesn't have", past_the_last),
        (
            "an older version's",
            include_bytes!("testdata/older-key.der").into(),
        ),
    ] {
        assert!(Keys::from_der(&other).is_none(), "{what}");
    }
}
