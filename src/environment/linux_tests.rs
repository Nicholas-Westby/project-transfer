use super::*;

#[test]
fn the_system_is_told_by_its_own_name() {
    let ubuntu = "NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 24.04.3 LTS\"\nID=ubuntu\n";
    assert_eq!(name(ubuntu).unwrap(), "Ubuntu 24.04.3 LTS");
    assert_eq!(name("ID=void\n"), None);
    let meminfo = "MemTotal:       32768000 kB\nMemFree:  1 kB\nMemAvailable:   2048 kB\n";
    assert_eq!(kept(meminfo, "MemTotal"), Some(32_768_000 * 1024));
    assert_eq!(kept(meminfo, "MemAvailable"), Some(2048 * 1024));
    assert_eq!(kept(meminfo, "Mem"), None);
}

#[test]
fn a_core_with_two_threads_counts_once() {
    let one = |id: u32| {
        format!(
            "processor : {id}\nmodel name : Intel(R) Xeon(R)\nphysical id : 0\ncore id : {}\n\n",
            id / 2
        )
    };
    let four: String = (0..4).map(one).collect();
    assert_eq!(
        processor_in(&four),
        (Some("Intel(R) Xeon(R)".into()), Some(2))
    );
    let arm = "processor : 0\nBogoMIPS : 48.00\nCPU implementer : 0x61\n\n";
    assert_eq!(processor_in(arm), (None, None));
}

#[test]
fn only_volumes_that_somebody_keeps_files_on_are_told() {
    let info = "\
22 27 0:21 / /proc rw,nosuid shared:12 - proc proc rw
27 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw
90 27 259:1 / /boot/efi rw,relatime shared:31 - vfat /dev/nvme0n1p1 rw
95 27 7:1 / /snap/core22/1621 ro,nodev shared:36 - squashfs /dev/loop1 ro
99 27 259:2 /var/lib/docker /var/lib/docker rw shared:1 - ext4 /dev/nvme0n1p2 rw
120 27 8:17 / /media/ana/My\\040disk rw,nosuid shared:70 - exfat /dev/sdb1 rw
130 27 259:2 /srv /srv/shared rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw
140 27 0:60 / /home/ana/away rw shared:80 - nfs4 nas:/files rw
150 27 0:61 / /run/user/1000 rw shared:81 - tmpfs tmpfs rw
";
    let all = mounts(info);
    let named: Vec<_> = all
        .iter()
        .map(|m| (called(&m.at, "/home/ana"), m.system.as_str()))
        .collect();
    let want = [("/", "ext4"), ("My disk", "exfat"), ("~/away", "nfs4")];
    assert_eq!(named, want.map(|(name, system)| (name.to_string(), system)));
    assert_eq!(all[0].source, "/dev/nvme0n1p2");
    // Somebody else's name.
    assert_eq!(called("/home/anabel", "/home/ana"), "Another volume");
    assert_eq!(called("/home", "/home/ana"), "/home");
    assert_eq!(called("/run/media/ana/USB", "/home/ana"), "USB");
}

#[test]
fn a_folder_on_another_computer_is_known_by_what_is_mounted_over_it() {
    let info = "\
27 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw
140 27 0:60 / /opt/team\\040tools rw shared:80 - nfs4 nas:/tools rw
150 27 8:17 / /opt/team\\040tools/local rw shared:81 - ext4 /dev/sdb1 rw
160 27 8:18 / /srv rw shared:82 - ext4 /dev/sdc1 rw
170 160 0:61 / /srv rw shared:83 - cifs //nas/srv rw
";
    for (folder, away) in [
        ("/opt/team tools", true),
        ("/opt/team tools/bin", true),
        ("/opt/team tools/local/bin", false),
        ("/opt/team toolsmith/bin", false),
        ("/srv/bin", true),
        ("/usr/bin", false),
        ("/", false),
    ] {
        assert_eq!(lies_away(info, folder), away, "{folder}");
    }
    assert!(!lies_away("", "/usr/bin"));
}
