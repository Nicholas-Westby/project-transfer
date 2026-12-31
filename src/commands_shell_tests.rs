use super::*;

#[cfg(unix)]
#[test]
fn the_shell_is_shell_then_the_login_shell_then_sh() {
    let some = |s: &str| Some(OsString::from(s));
    assert_eq!(
        choose_shell(some("/bin/fish"), || some("/bin/bash")),
        "/bin/fish"
    );
    // An app opened outside a session may have an empty or no $SHELL.
    assert_eq!(choose_shell(some(""), || some("/bin/bash")), "/bin/bash");
    assert_eq!(choose_shell(None, || some("/bin/bash")), "/bin/bash");
    assert_eq!(choose_shell(None, || None), "/bin/sh");
}

#[cfg(unix)]
#[test]
fn the_user_database_names_the_shell_by_its_full_path() {
    // A container may run as a user the database doesn't list.
    if let Some(shell) = passwd_shell() {
        assert!(Path::new(&shell).is_absolute(), "{shell:?}");
    }
}

/// Its folder can have any name, and that is never read as code.
#[test]
fn a_shell_starts_the_app_whatever_its_folder_is_called() {
    let line = by_name("/Users/ana/It's $HOME/Project Transfer", "environment");
    assert_eq!(
        line,
        r"exec '/Users/ana/It'\''s $HOME/Project Transfer' environment"
    );
}

/// Whatever the shell, one that a script's user might have.
#[cfg(unix)]
#[test]
fn the_app_takes_the_place_of_the_shell() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("it's $HOME");
    crate::environment::testing::write_script(&program, "echo \"$1 $$\"");
    let line = by_name(program.to_str().unwrap(), "environment");
    for shell in ["sh", "bash", "zsh", "dash", "ksh", "fish", "csh", "tcsh"] {
        // Not every computer has each.
        let Ok(child) = in_shell(OsStr::new(shell), &line, &[])
            .stdout(std::process::Stdio::piped())
            .spawn()
        else {
            continue;
        };
        let pid = child.id();
        let out = child.wait_with_output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            said.ends_with(&format!("environment {pid}\n")),
            "{shell}: {said}"
        );
    }
}

/// These two start no script with the options that the others take.
#[cfg(unix)]
#[test]
fn a_c_shell_reads_what_its_user_has_it_do_at_login() {
    let home = tempfile::tempdir().unwrap();
    let says = "setenv GARDEN roses\n";
    std::fs::write(home.path().join(".login"), says).unwrap();
    for shell in ["csh", "tcsh"] {
        let mut c = in_shell(OsStr::new(shell), "printenv GARDEN", &[]);
        // Not every computer has each.
        if let Ok(out) = c.env("HOME", home.path()).output() {
            assert_eq!(out.stdout, b"roses\n", "{shell}: {out:?}");
        }
    }
}

fn pair(var: &str, value: &str) -> (String, String) {
    (var.into(), value.into())
}

/// A script is as its user wrote it where there is nothing to set again.
#[test]
fn only_a_shared_secret_is_set_again() {
    let env = [
        pair("INPUT_TAG", "1"),
        pair("GITHUB_TOKEN", "key"),
        pair("CONFIG_A", "2"),
        pair("CHAIN_FOLDER", "/dev"),
        pair("A; rm x", "3"),
    ];
    let (first, carried) = over_profile(OsStr::new("/bin/zsh"), &env);
    let again = "export GITHUB_TOKEN=\"$PROJECT_TRANSFER_SECRET_0\"; \
                 unset PROJECT_TRANSFER_SECRET_0; ";
    assert_eq!(first, again);
    assert_eq!(carried, [pair("PROJECT_TRANSFER_SECRET_0", "key")]);
    let nothing = (String::new(), Vec::new());
    let shell = OsStr::new("/bin/zsh");
    assert_eq!(over_profile(shell, &env[..1]), nothing);
    // Its words for this aren't known.
    assert_eq!(over_profile(OsStr::new("/bin/tcsh"), &env), nothing);
}

/// In each shell there is here: the profile of a login shell sets variables
/// after the ones the app hands on.
#[cfg(unix)]
#[test]
fn a_shared_secret_wins_over_the_users_profile() {
    let home = tempfile::tempdir().unwrap();
    let says = "export GARDEN_TOKEN=from-the-profile\n";
    for file in [".profile", ".bash_profile", ".zprofile"] {
        std::fs::write(home.path().join(file), says).unwrap();
    }
    let fish = home.path().join(".config/fish");
    std::fs::create_dir_all(&fish).unwrap();
    let says = "set -gx GARDEN_TOKEN from-the-profile\n";
    std::fs::write(fish.join("config.fish"), says).unwrap();
    let value = "it's a \"key\" $HOME `id` \\n\nfür";
    let env = [pair("GARDEN_TOKEN", value)];
    let script = "printf '%s' \"$GARDEN_TOKEN\"; env | grep -c ^PROJECT_TRANSFER_SECRET_";
    let mut tried = 0;
    for shell in ["sh", "bash", "zsh", "dash", "ksh", "fish"] {
        let run = |mut c: std::process::Command| {
            c.env("HOME", home.path()).envs(env.clone());
            c.env_remove("ZDOTDIR").env_remove("XDG_CONFIG_HOME");
            c.output()
        };
        let Ok(out) = run(in_shell(OsStr::new(shell), script, &env)) else {
            continue;
        };
        tried += 1;
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        assert_eq!(said, format!("{value}0\n"), "{shell}: {out:?}");
        // The profile was read, or the test would show nothing.
        let mut plain = std::process::Command::new(shell);
        plain.args(["-lc", "printf '%s' \"$GARDEN_TOKEN\""]);
        let out = run(plain).unwrap();
        assert_eq!(out.stdout, b"from-the-profile", "{shell}");
    }
    assert!(tried > 0);
}
