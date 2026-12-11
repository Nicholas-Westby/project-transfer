//! A program's side of the control API: where it is and its token, read
//! from the file as a program would, and requests over real HTTP.
#![allow(dead_code)]

use crate::core_support::wait;
use project_transfer::core::{AppCore, ControlState};
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

/// Where the API is and its token, as a program reads them from the file.
pub struct Api {
    pub url: String,
    pub token: String,
    pub file: PathBuf,
}

pub fn api(core: &AppCore) -> Api {
    wait(core, "the control API to start", |s| {
        matches!(s.control, ControlState::On { .. })
    });
    let ControlState::On { url, file } = core.state().control.clone() else {
        unreachable!()
    };
    let shown: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(shown["url"], url.as_str(), "the file says where it is");
    Api {
        url,
        token: shown["token"].as_str().unwrap().to_string(),
        file,
    }
}

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .into()
}

impl Api {
    pub fn get(&self, path: &str, token: Option<&str>) -> (u16, String) {
        let mut ask = agent().get(format!("{}{path}", self.url));
        if let Some(t) = token {
            ask = ask.header("Authorization", format!("Bearer {t}"));
        }
        let mut answer = ask.call().unwrap();
        let body = answer.body_mut().read_to_string().unwrap();
        (answer.status().as_u16(), body)
    }

    /// What comes back for `request` sent as it is, up to the hang-up.
    /// `{host}` and `{token}` in it are filled in.
    pub fn raw(&self, request: &str) -> String {
        use std::io::{Read, Write};
        let at = self.url.strip_prefix("http://").unwrap();
        let request = request
            .replace("{host}", at)
            .replace("{token}", &self.token);
        let mut tcp = std::net::TcpStream::connect(at).unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
        tcp.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        tcp.read_to_string(&mut answer).unwrap();
        answer
    }

    pub fn json(&self, path: &str) -> (u16, Value) {
        let (status, body) = self.get(path, Some(&self.token));
        (status, serde_json::from_str(&body).unwrap())
    }

    pub fn run(&self, body: Value) -> (u16, Value) {
        self.post("/v1/run", body)
    }

    pub fn transfer(&self, body: Value) -> (u16, Value) {
        self.post("/v1/transfer", body)
    }

    pub fn post(&self, path: &str, body: Value) -> (u16, Value) {
        let mut answer = agent()
            .post(format!("{}{path}", self.url))
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Content-Type", "application/json")
            .send(body.to_string())
            .unwrap();
        let text = answer.body_mut().read_to_string().unwrap();
        (
            answer.status().as_u16(),
            serde_json::from_str(&text).unwrap(),
        )
    }
}
