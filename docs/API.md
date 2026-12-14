# Integrating StemBatch

The Rust crate and the command-line interface run locally. A host app can spawn `stembatch-rs` with an argument array and read JSON. There is no HTTP listener to configure. Use a separate, writable workspace for each user. Never use a workspace from an untrusted source since it can supply executables.

## Give the player relevant choices

```python
import json
from pathlib import Path
import subprocess

root = Path("work").resolve()
root.mkdir(exist_ok=True)
binary = Path("target/release/stembatch-rs")
if not binary.is_file():
    binary = binary.with_suffix(".exe")

def ask(*args):
    p = subprocess.run([binary.resolve(), *args], capture_output=True)
    if p.returncode:
        raise RuntimeError(p.stderr.decode("utf-8", errors="replace"))
    return json.loads(p.stdout)

for choice in ask("select", root, "other", "guitar")["options"]:
    print(choice["id"], choice["ready"], choice["model"]["totalBytes"])
    print(choice["model"]["sourceUrl"], choice["model"]["authorTermsUrl"])
```

The selector returns `studio-guitar` and `cpu6`. The first targets guitar specifically. The second runs a general six-part model. If the user selects an invalid pair, such as vocals and kick drum, the process exits with an error. Read `state.engineReady`, `state.memoryReady`, `state.installed` and `state.reason` before offering a download. A positive result is a preflight check, not a reservation of RAM.

In Rust, add `stembatch = { path = "../StemBatch" }` to your dependencies, adapting the path to your checkout.

```rust
fn main() -> Result<(), String> {
    let root = std::path::Path::new("work").canonicalize().map_err(|e| e.to_string())?;
    println!("{}", stembatch::studio::select(&root, "vocals", "choir")?);
    Ok(())
}
```

## Audio setup

1. Create `work/.tools/rust-separator`. Place trusted FFmpeg and ffprobe executables in `work/.tools`. Use the platform's executable suffix.
2. Build the workers in [rust-stem-separator](https://github.com/tnzxpool/rust-stem-separator/tree/1ae4119315e73ac7e51ff16961ac3634a53b7364) with `cargo build --locked --release --features legacy-demucs,specialist-bs --bin stems-rs --bin stem-specialist`. Put the required workers in `work/.tools` and make the matching ONNX Runtime available to the loader. Follow that project's dependency notes. For a specialist alone, build only `specialist-bs` and `stem-specialist`.
3. On Windows the six-stem path checks the RC2 engine fingerprint. To use your own trusted build, set **both** `STEMBATCH_WINDOWS_ENGINE_BYTES` and `STEMBATCH_WINDOWS_ENGINE_SHA256` at compile time for StemBatch. Use the exact file length and lowercase SHA-256 of your verified `stems-rs.exe`. A changed binary will fail verification. The four- and five-stem paths additionally need a compatible `scnet-audio` worker and the pinned SCNet model, supplied separately.
4. Run `stembatch-rs model-readiness work`. The CPU profile check requires at least 2,500 MiB available. Specialist jobs also check duration-dependent memory at execution. The code queries Windows memory status, Linux MemAvailable or macOS vm_stat. It does not choose a GPU automatically.
5. Present the [model information](../MODELS.md) to the user. Only after they approve a specific, permitted model, run `stembatch-rs install-profile work cpu6 --consent`, replacing `cpu6` if needed. The CLI has no bulk consent switch. Check readiness again.

## Process a file

Place an authorized MP3 in `work/collections/local-demo/sources/source.mp3`. Pass an absolute path to the source file. Pick a fresh `local-` ID for each job.

```sh
stembatch-rs local-media-direct work local-demo "$PWD/work/collections/local-demo/sources/source.mp3" "Quartetto" "Aurora" --model cpu6
```

With the engine, runtime and model ready, the job prepares audio, validates the output and reports the results. Media jobs may emit progress lines before the final JSON. Check the exit code before reading results. Keep stdout and stderr separate. Leave the input intact.

## Command map

| Task | Entry point |
| --- | --- |
| Inspect sources, byte counts and filter triples | `model-catalog` and `model_catalog::catalog` |
| Inspect all profiles or a single route | `model-readiness ROOT` and `select ROOT SOURCE TARGET` |
| Prepare a set without running it | `titles ROOT ID "Artist - Title"` or `list-file ROOT ID FILE.txt` |
| Validate, plan and reserve structured jobs | `normalize`, `plan`, `reserve` and [job.rs](../src/job.rs) |
| Execute a structured plan | `run-mp3-direct` or `run` for the separate legacy workflow |
| Import a file | `local-mp3`, `local-mp3-direct`, `local-media-direct` for MP3, MP4, M4A or WebM as supported by the selected model |
| Process a single specialist target | `studio_pass` or `studio-pass ROOT JOB PROFILE FRAMES` |
| Check legacy output and export | `verify-stems` and `vf-export ROOT RESULT.json EXPORT_ID` |
| Optional online inputs | `playlist`, `youtube-direct` and `--fetch-lyrics` use external services. Check permissions and service terms first. |

For a specialist pass, use a fresh `local-recalc-` ID followed by 32 hexadecimal characters. Copy the chosen stem to `collections/JOB/sources/source.mp3` under the workspace. Pass the exact frame count at 44.1 kHz, up to two hours. For `studio-choir`, the resulting file is `collections/JOB/separated-mp3/choir.mp3`. The host handles auditioning, mixing and saving the user's choice.

[Back to StemBatch](../README.md)
