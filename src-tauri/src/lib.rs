pub mod depots;
pub mod engine;
pub mod language;
pub mod limit;
pub mod place;
pub mod records;
pub mod report;
pub mod settings;
pub mod sys;
pub mod tool;
pub mod updates;
pub mod watch;

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Fail {
    pub code: &'static str,
    pub args: Vec<String>,
}

impl Fail {
    pub fn new(code: &'static str) -> Self {
        Fail { code, args: vec![] }
    }
    pub fn with(code: &'static str, args: &[&str]) -> Self {
        Fail { code, args: args.iter().map(|s| s.to_string()).collect() }
    }
}
