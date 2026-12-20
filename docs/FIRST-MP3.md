# Separate your first MP3

[README](../README.md) · [Integration guide](API.md) · [Model terms](../MODELS.md)

This path uses one authorized MP3 and the CPU six-stem profile, `cpu6`. The Windows commands use PowerShell. Run them from the StemBatch repository root. The [quick start](../README.md#quick-start) works without these prerequisites.

## Prepare the workspace and worker

Use a dedicated workspace you control. StemBatch can run executables from it. The example uses a new job named `local-demo`.

```powershell
New-Item -ItemType Directory -Force work/.tools/rust-separator, work/collections/local-demo/sources
```

On Linux or macOS:

```sh
mkdir -p work/.tools/rust-separator work/collections/local-demo/sources
```

Place trusted FFmpeg and ffprobe binaries in `work/.tools`. Build the worker in the [pinned separator checkout](https://github.com/tnzxpool/rust-stem-separator/tree/1ae4119315e73ac7e51ff16961ac3634a53b7364) following its native dependency instructions:

```sh
cargo build --locked --release --features legacy-demucs --bin stems-rs
```

Copy the resulting `stems-rs` executable to StemBatch's `work/.tools`. Make the matching ONNX Runtime available to the loader. On Windows include the `.exe` suffix for all three executables. Return to the StemBatch checkout.

## Windows build

The Windows build checks the worker’s size and SHA-256. For a trusted worker you built yourself, configure **both** values in the same PowerShell session before compiling StemBatch. Rebuild StemBatch when that worker changes. Keep the variables set when building your own Rust app as well.

```powershell
$worker = Get-Item -LiteralPath 'work/.tools/stems-rs.exe'
$env:STEMBATCH_WINDOWS_ENGINE_BYTES = [string]$worker.Length
$env:STEMBATCH_WINDOWS_ENGINE_SHA256 = (Get-FileHash -LiteralPath $worker.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
cargo build --locked --release
```

On Linux and macOS use the matching native tools and run `cargo build --locked --release` without these Windows variables.

## Inspect and install

Run these from the StemBatch checkout. The commands use Cargo so the CLI does not have to be on your PATH.

```sh
cargo run --quiet --locked --release -- model-catalog
cargo run --quiet --locked --release -- model-readiness work
```

Find `cpu6` in the profiles. Review its source, terms and download size with the user. Resolve missing executables first. Only after explicit consent for that model, run:

```sh
cargo run --quiet --locked --release -- install-profile work cpu6 --consent
cargo run --quiet --locked --release -- model-readiness work
```

Check the profile again. The Windows layout below includes the input file you will copy in the next step.

```text
work/
  .tools/
    ffmpeg.exe
    ffprobe.exe
    stems-rs.exe
    rust-separator/
      htdemucs_6s.onnx
      htdemucs_6s.json
  collections/
    local-demo/
      sources/
        source.mp3
```

## Run one job

Copy your MP3 into the source location shown above. Leave the original intact. Choose **one** of these routes for the job.

**Rust API.** The [local MP3 example](../examples/local_mp3.rs) calls the library in-process. Run it from the checkout with the same build settings as above.

```sh
cargo run --quiet --locked --release --example local_mp3
```

**Optional CLI.** In PowerShell:

```powershell
$source = (Resolve-Path -LiteralPath 'work/collections/local-demo/sources/source.mp3').Path
cargo run --quiet --locked --release -- local-media-direct work local-demo $source "Quartetto" "Aurora" --model cpu6
```

In a POSIX shell:

```sh
cargo run --quiet --locked --release -- local-media-direct work local-demo "$PWD/work/collections/local-demo/sources/source.mp3" "Quartetto" "Aurora" --model cpu6
```

After a successful run, open `work/collections/local-demo/result.json`. Check that `status` is `complete` and follow `songs[0].folder`. That directory contains `manifest.json` and `separated-mp3/`. The latter contains the mix (`audio.mp3`) and stems. The report also includes the VoiceFollowing handoff.

## If it stops

| Symptom | Check |
| --- | --- |
| Missing workspace or source | The workspace must exist. The resolved source must be inside the current job's `sources` directory. |
| Engine unavailable | Check tool names, location, runtime and the Windows build settings above. |
| Profile unavailable | Inspect `engineReady`, `memoryReady`, `installed` and `reason`. A preflight check does not reserve memory. |
| Job ID already used | Use a fresh `local-` ID for a different file or request. Keep the existing job intact. |
| A JSON parser fails | Check the process exit code. Media jobs may emit progress before the final JSON. Read the report for the current successful job. |
