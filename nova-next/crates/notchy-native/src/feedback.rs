// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What someone writes in Settings › Support goes to a Google Form: there is no server, nobody needs an
//! account, and nothing is sent before they press Send.
use std::{path::Path, time::Duration};

use nova_core::http::{encode_component as enc, request};
use serde_json::Value;

const FORM: &str = "https://docs.google.com/forms/d/e/1FAIpQLSd_VJR20dEsnDYkljqeYnpxDh_LVWs4MlA3WeKX4pqoP8xlJQ/formResponse";
/// As long as the page lets it be.
const MOST: usize = 4000;
/// An older end of the app says nothing about today's.
const RECENT: Duration = Duration::from_secs(30 * 24 * 3600);

/// The form's answers. None: there is nothing to say.
fn answers(v: &Value, about: &str) -> Option<String> {
    let text = |k: &str, most| v[k].as_str().unwrap_or("").trim().chars().take(most).collect::<String>();
    let said = text("text", MOST);
    if said.is_empty() {
        return None;
    }
    // the form knows these two words only
    let kind = if v["kind"] == "idea" { "اقتراح" } else { "مشكلة" };
    let all = [("55941425", kind), ("108667291", &said), ("6539504", &text("reply", 200)), ("420921373", if v["about"] == true { about } else { "" })];
    Some(all.iter().map(|(n, a)| format!("entry.{n}={}", enc(a))).collect::<Vec<_>>().join("&"))
}

/// The version, and why the app last ended by itself (error.txt, see main.rs).
fn about(dir: &Path) -> String {
    let file = dir.join("error.txt");
    let recent = std::fs::metadata(&file).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a < RECENT));
    let why = std::fs::read_to_string(file).ok().filter(|_| recent).and_then(|t| Some(t.split("\n\n").nth(1)?.chars().take(1000).collect::<String>()));
    format!("Notchy {}, Windows build {}\n{}", env!("CARGO_PKG_VERSION"), nova_sys::taskbar::windows_build(), why.unwrap_or_default())
}

pub fn send(dir: &Path, v: &Value) -> bool {
    let Some(body) = answers(v, &about(dir)) else { return false };
    // a test run may send it somewhere else
    let to = std::env::var("NOTCHY_FORM").ok().filter(|_| std::env::var_os("NT_PICTURES").is_some()).unwrap_or(FORM.into());
    request("POST", &to, "Content-Type: application/x-www-form-urlencoded\r\n", Some(body.as_bytes()), 15000).is_ok_and(|r| r.ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fills_the_form() {
        assert_eq!(answers(&json!({ "kind": "bug", "text": "  \n" }), "x"), None);
        let all = answers(&json!({ "kind": "idea", "text": "a & b=c", "reply": "", "about": true }), "v 1").unwrap();
        assert_eq!(all, format!("entry.55941425={}&entry.108667291=a%20%26%20b%3Dc&entry.6539504=&entry.420921373=v%201", enc("اقتراح")));
        // the version stays home unless they let it go
        assert!(answers(&json!({ "text": "a", "about": false }), "v 1").unwrap().ends_with("entry.420921373="));
    }
}