//! Shared secrets for the window's tests and screens.

use super::remote::{self, DEPS, DESKTOP};
use project_transfer::core::UiState;
use project_transfer::secrets::{self, Secret, SecretId};

pub fn secret(n: u128, name: &str, value: &str) -> Secret {
    Secret {
        id: SecretId::from_u128(n),
        name: name.into(),
        value: value.into(),
    }
}

pub fn token() -> Secret {
    secret(801, "GITHUB_TOKEN", "ghp_a-token")
}

pub fn registry() -> Secret {
    secret(802, "CONFIG_REGISTRY", "https://npm.example.test")
}

/// Two secrets, of which Fetch dependencies gets the first one and names
/// the other, and which another computer runs.
pub fn with(s: &mut UiState) {
    s.secrets = vec![registry(), token()];
    let p = &mut s.projects[0];
    let place = (p.id, DEPS);
    let c = p.commands.iter_mut().find(|c| c.id == DEPS).unwrap();
    c.line = "npm ci --registry \"$CONFIG_REGISTRY\"".into();
    remote::kept_for(s, &[DESKTOP]);
    secrets::give(&mut s.projects, token().id, &[place], 5);
}
