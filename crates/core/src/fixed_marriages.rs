//! Permanently married couples, read from a JSON file.
//!
//! ```json
//! { "couples": [ { "members": ["123", "456"], "draw": false } ] }
//! ```
//!
//! Ids are strings because Discord snowflakes do not fit exactly in a JSON number.
//! `draw` decides whether other members may be drawn as this couple's partner (default `false`).

use std::path::Path;

use anyhow::{ensure, Context, Result};
use serde::Deserialize;

use crate::models::FixedCouple;

#[derive(Deserialize)]
struct File {
    couples: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    members: [String; 2],
    #[serde(default)]
    draw: bool,
}

/// Parse the JSON text.
pub fn parse(json: &str) -> Result<Vec<FixedCouple>> {
    let file: File = serde_json::from_str(json).context("fixed marriages file is not valid JSON")?;
    file.couples
        .into_iter()
        .map(|entry| {
            let [first, second] = entry.members;
            let a: u64 = first
                .parse()
                .with_context(|| format!("member id '{first}' is not a number"))?;
            let b: u64 = second
                .parse()
                .with_context(|| format!("member id '{second}' is not a number"))?;
            ensure!(a != b, "a couple cannot contain the same id twice: '{first}'");
            Ok(FixedCouple { a, b, draw: entry.draw })
        })
        .collect()
}

/// Load the file. A missing file (or a directory where the file should be, which is what
/// Docker creates when a bind mount source does not exist) means no couples.
pub fn load(path: &Path) -> Result<Vec<FixedCouple>> {
    if path.is_dir() || !path.exists() {
        tracing::warn!(path = %path.display(), "no fixed marriages file; none will be applied");
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("cannot read {}", path.display()))?;
    parse(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_couples_and_defaults_draw_to_false() {
        let couples = parse(
            r#"{"couples": [
                {"members": ["808972376619483137", "1323240254953750618"], "draw": false},
                {"members": ["1578770134104023040", "2"], "draw": true},
                {"members": ["3", "4"]}
            ]}"#,
        )
        .unwrap();
        assert_eq!(couples.len(), 3);
        assert_eq!(couples[0].a, 808972376619483137);
        assert!(!couples[0].draw);
        assert!(couples[1].draw);
        assert!(!couples[2].draw);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse("not json").is_err());
        assert!(parse(r#"{"couples": [{"members": ["1", "x"]}]}"#).is_err());
        assert!(parse(r#"{"couples": [{"members": ["5", "5"]}]}"#).is_err());
        // Numbers are rejected on purpose: they lose precision for snowflakes.
        assert!(parse(r#"{"couples": [{"members": [1, 2]}]}"#).is_err());
    }

    #[test]
    fn missing_file_means_no_couples() {
        let path = std::env::temp_dir().join("rolebot-no-such-fixed-marriages.json");
        assert!(load(&path).unwrap().is_empty());
    }
}
