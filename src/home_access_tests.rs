use super::*;
use windows_sys::Win32::Security::Authorization::ConvertSecurityDescriptorToStringSecurityDescriptorW;
use windows_sys::Win32::Security::UNPROTECTED_DACL_SECURITY_INFORMATION;

/// Who may do what with `path`, as the system writes it.
fn list(path: &Path) -> String {
    let held = descriptor(&wide(path.as_os_str())).unwrap();
    let mut text: *mut u16 = null_mut();
    // SAFETY: the descriptor lives as long as `held`, `text` takes a
    // string to free, and nobody asks for its length.
    let ok = unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            held.0,
            SDDL_REVISION_1,
            DACL_SECURITY_INFORMATION,
            &raw mut text,
            null_mut(),
        )
    };
    assert_ne!(ok, 0, "{}", io::Error::last_os_error());
    written(Local(text.cast()))
}

#[test]
fn a_data_home_open_to_others_is_kept_to_its_user_with_all_that_is_in_it() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir(&home).unwrap();
    // As under a folder that lets every account read: Everyone (WD), with
    // what the folders above pass down.
    let everyone = "D:(A;OICI;FR;;;WD)";
    let added = DACL_SECURITY_INFORMATION | UNPROTECTED_DACL_SECURITY_INFORMATION;
    set(&wide(home.as_os_str()), everyone, added).unwrap();
    std::fs::create_dir(home.join("identity")).unwrap();
    std::fs::write(home.join("identity/key"), "secret").unwrap();
    for open in ["", "identity", "identity/key"] {
        let said = list(&home.join(open));
        assert!(said.contains(";;;WD)"), "{open}: {said}");
    }

    keep(&home).unwrap();
    std::fs::write(home.join("token"), "secret").unwrap();
    let me = user().unwrap();
    for (kept, passed_down) in [
        ("", false),
        ("identity", true),
        ("identity/key", true),
        ("token", true),
    ] {
        let said = list(&home.join(kept));
        // Three entries and no other: the system, the administrators and
        // one more, its user, whom the system may write by another name.
        assert_eq!(said.matches("(A;").count(), 3, "{kept}: {said}");
        for who in ["SY", "BA"] {
            assert!(said.contains(&format!(";FA;;;{who})")), "{kept}: {said}");
        }
        assert!(!said.contains("WD"), "{kept}: {said}");
        // Each entry inside is one the home passed down (ID).
        assert_eq!(
            said.matches("ID;FA").count() == 3,
            passed_down,
            "{kept}: {said}"
        );
    }
    assert!(own(&wide(home.as_os_str())).unwrap());

    // A home with permissions of its own is left as it is.
    let narrower = format!("D:(A;OICI;FA;;;{me})");
    let own_list = DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION;
    set(&wide(home.as_os_str()), &narrower, own_list).unwrap();
    keep(&home).unwrap();
    assert_eq!(list(&home).matches("(A;").count(), 1);
}
