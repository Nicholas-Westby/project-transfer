use super::*;

const UBUNTU: &str = "PRETTY_NAME=\"Ubuntu 26.04.1 LTS\"\nNAME=\"Ubuntu\"\nVERSION_ID=\"26.04\"\n\
                      ID=ubuntu\nID_LIKE=debian\nUBUNTU_CODENAME=resolute\n";

#[test]
fn each_family_gets_its_own_package_manager_and_package() {
    let apt = Some("sudo apt install libxkbcommon-x11-0");
    let dnf = Some("sudo dnf install libxkbcommon-x11");
    for (os_release, want) in [
        (UBUNTU, apt),
        ("ID=debian\n", apt),
        ("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n", apt),
        ("ID=fedora\nVERSION_ID=43\n", dnf),
        ("ID=\"rocky\"\nID_LIKE=\"rhel centos fedora\"\n", dnf),
        (
            "ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n",
            Some("sudo zypper install libxkbcommon-x11-0"),
        ),
        (
            "ID=manjaro\nID_LIKE=arch\n",
            Some("sudo pacman -S libxkbcommon-x11"),
        ),
        ("ID=gentoo\n", None),
        ("", None),
    ] {
        assert_eq!(command_for(os_release, true), want, "{os_release}");
    }
}

#[test]
fn only_its_own_id_fields_name_the_system() {
    // VERSION_ID and the like share the ID's letters.
    let os_release = "VERSION_ID=ubuntu\nIDENTITY=debian\nID=gentoo\n";
    assert_eq!(command_for(os_release, true), None);
}

#[test]
fn apt_without_package_lists_fetches_them_first() {
    assert_eq!(
        command_for(UBUNTU, false),
        Some("sudo apt update && sudo apt install libxkbcommon-x11-0")
    );
    let fedora = "ID=fedora\n";
    assert_eq!(command_for(fedora, false), command_for(fedora, true));
}

#[test]
fn package_lists_are_found_by_their_file_names() {
    let dir = tempfile::tempdir().unwrap();
    assert!(!apt_lists_present(&dir.path().join("missing")));
    // What a container image's lists folder keeps.
    std::fs::write(dir.path().join("lock"), "").unwrap();
    std::fs::create_dir(dir.path().join("partial")).unwrap();
    assert!(!apt_lists_present(dir.path()));
    let list = "ports.ubuntu.com_ubuntu-ports_dists_resolute_main_binary-arm64_Packages.lz4";
    std::fs::write(dir.path().join(list), "").unwrap();
    assert!(apt_lists_present(dir.path()));
}

#[cfg(target_os = "linux")]
#[test]
fn a_library_loads_only_if_the_linker_finds_it() {
    assert!(loadable("libc.so.6"));
    assert!(!loadable("libno-such-library.so.0"));
}
