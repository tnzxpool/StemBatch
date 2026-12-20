# Integrating StemBatch

[Quick start](../README.md#quick-start) · [Rust](#rust) · [Selection result](#reading-a-selection) · [Python](#python) · [Command map](#command-map)

## Rust

Follow the [Cargo setup](../README.md#use-stembatch-in-your-app) to add the library to your project. All paths below refer to a workspace that your application controls. Use a separate directory per user. StemBatch can run executables from the workspace.

| Your app needs to | Rust entry point under `stembatch::` |
| --- | --- |
| Inspect model sizes and terms | `model_catalog::catalog()` |
| Check tools and installed models | `model_profiles::all_profiles(&root)` |
| Get options for a source and target | `studio::select(&root, source, target)` |
| Validate a structured request and plan MP3 output | `job::validate(&spec)` then `job::plan_job_direct(&job, &root)` |
| Process a staged local file with cpu6 | `local_mp3_direct::run_media(&request, &root)` |

The [direct Rust example](../examples/local_mp3.rs) builds a `DirectLocalJob` and reads the resulting folder. The call runs synchronously and launches the audio workers. In a GUI, use a background thread and handle the returned error before displaying a result. The host supplies the workspace, source file, model choice and permission to install assets.

Use [studio.rs](../src/studio.rs) to check source and target names. [first_route.rs](../examples/first_route.rs) shows how to read the result of `studio::select`.

## Reading a selection

For `other` → `guitar`, the selector offers a guitar specialist and a general six-part model. This abbreviated response shows what to inspect:

```json
{
  "schema": 1,
  "sourceRole": "other",
  "targetRole": "guitar",
  "options": [
    {"id": "studio-guitar", "ready": false},
    {"id": "cpu6", "ready": false}
  ]
}
```

Each option also includes `model` (source, size, terms) and `state` (engine, memory and installed assets). Check `state.reason` for the next missing prerequisite. Readiness does not reserve memory. A pair such as `vocals` → `kick` is invalid and returns an error instead of unavailable options.

## Audio setup

For a single working configuration, follow the [six-stem walkthrough](FIRST-MP3.md). It covers the Windows build variables, tools, model consent, source staging and output locations.

### Additional profiles

- Build the workers in [rust-stem-separator](https://github.com/tnzxpool/rust-stem-separator/tree/1ae4119315e73ac7e51ff16961ac3634a53b7364) with `cargo build --locked --release --features legacy-demucs,specialist-bs --bin stems-rs --bin stem-specialist`. Put the required workers in `work/.tools` and make the matching ONNX Runtime available to the loader. Follow that project's dependency notes. For a specialist alone, build only `specialist-bs` and `stem-specialist`.
- The four- and five-stem paths additionally need a compatible `scnet-audio` worker and the pinned SCNet model, supplied separately.
- Run `stembatch-rs model-readiness work`. The CPU profile check requires at least 2,500 MiB available. Specialist jobs also check duration-dependent memory at execution. The code queries Windows memory status, Linux MemAvailable or macOS vm_stat. It does not choose a GPU automatically.
- Present the [model information](../MODELS.md) to the user. Only after they approve a specific, permitted model, run `stembatch-rs install-profile work cpu6 --consent`, replacing `cpu6` if needed. The CLI has no bulk consent switch. Check readiness again.

## Python

For hosts that cannot call Rust directly, the optional `stembatch-rs` binary accepts an argument list. Run the [Python example](../examples/select_route.py) from the checkout with Python 3.7 or later:

```sh
cargo build --locked --release
python examples/select_route.py
```

The example respects `CARGO_TARGET_DIR` and keeps stdout and stderr separate.

| CLI outcome | Host action |
| --- | --- |
| Selector exits 0 | Read JSON from stdout and inspect each option. |
| Selector exits 1 | Read the JSON error on stderr. Do not match localized message strings. |
| Title submission exits 2 | Inspect stdout for `needs_review` or `partial`. |
| Local media job exits 0 | Progress can precede JSON. Read the [job report](FIRST-MP3.md#run-one-job) for that job. |

## Command map

Run these commands from the repository root after creating a `work` directory. The first plans a collection under `work/collections/set01`. The second lists guitar models. Neither processes audio.

```sh
cargo run --quiet --locked --release -- titles work set01 "Quartetto - Aurora" --model cpu6
cargo run --quiet --locked --release -- select work other guitar
```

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
