//! Run after completing docs/FIRST-MP3.md through "Inspect and install".
//! Stage an authorized MP3 in work/collections/local-demo/sources/source.mp3.
use std::path::Path;
use stembatch::job::BaseModel;
use stembatch::local_mp3_direct::{run_media, DirectLocalJob};

fn main() -> Result<(), String> {
    let root = Path::new("work").canonicalize().map_err(|e| e.to_string())?;
    let request = DirectLocalJob {
        job_id: "local-demo".into(),
        source_mp3: root.join("collections/local-demo/sources/source.mp3"),
        artist: "Quartetto".into(),
        title: "Aurora".into(),
        fetch_lyrics: false,
        model: BaseModel::Cpu6,
    };
    let report = run_media(&request, &root)?;
    println!("{}", report["songs"][0]["folder"]);
    Ok(())
}
