//! List compatible guitar models without downloading assets or reading audio.
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), String> {
    let workspace = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("work"));
    fs::create_dir_all(&workspace).map_err(|e| e.to_string())?;
    let root = workspace.canonicalize().map_err(|e| e.to_string())?;
    let result = stembatch::studio::select(&root, "other", "guitar")?;
    let options = result["options"].as_array().ok_or("Missing options")?;
    for option in options {
        let id = option["id"].as_str().ok_or("Missing model ID")?;
        let ready = option["ready"].as_bool().ok_or("Missing readiness flag")?;
        println!("{id}: ready={ready}");
    }
    Ok(())
}
