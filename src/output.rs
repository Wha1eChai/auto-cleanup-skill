use std::fs;
use std::path::Path;

use anyhow::Result;

pub const SCHEMA_VERSION: &str = "2026-03-09.v1";

pub fn write_output(path: Option<&Path>, content: &str) -> Result<()> {
    if let Some(path) = path {
        fs::write(path, content)?;
    } else {
        println!("{content}");
    }
    Ok(())
}
