# StemBatch

StemBatch is a Rust library for audio source separation. Use it to plan a batch, select a model for a particular instrument and run local workers that write MP3 stems and a JSON report. You can call it directly from your app without installing VoiceFollowing.

[API guide](docs/API.md) · [First MP3](docs/FIRST-MP3.md) · [Python example](examples/select_route.py) · [Model requirements](MODELS.md)

## Quick start

With [Rust and Cargo](https://rustup.rs/) installed, run the following from the repository root. The example creates a workspace and asks which models can extract guitar from the residual track (`other`). It needs no audio, workers or model weights.

```sh
cargo run --locked --release --example first_route -- work
```

Expected output in a fresh workspace:

```text
studio-guitar: ready=false
cpu6: ready=false
```

Both models support the request. `ready=false` means a local prerequisite is missing. Inspect `state.reason` in the [selection result](docs/API.md#reading-a-selection) to find out which one.

## Use StemBatch in your app

Clone StemBatch next to your Rust project. Add this entry to the existing `[dependencies]` section of your app's `Cargo.toml`:

```toml
stembatch = { path = "../StemBatch" }
```

A minimal `src/main.rs`:

```rust
fn main() -> Result<(), String> {
    let path = std::path::Path::new("work");
    std::fs::create_dir_all(path).map_err(|e| e.to_string())?;
    let root = path.canonicalize().map_err(|e| e.to_string())?;
    let choices = stembatch::studio::select(&root, "other", "guitar")?;
    println!("{choices}");
    Ok(())
}
```

Run `cargo run` from your app's directory. The returned JSON includes the compatible models, their download sizes and local availability. See [first_route.rs](examples/first_route.rs) for how to read individual options.

## Process audio

The [local MP3 example](examples/local_mp3.rs) runs a six-stem job with `cpu6`. It writes a mix plus vocals, drums, bass, guitar, piano and other. Follow the [setup guide](docs/FIRST-MP3.md) to install the worker and weights. On Windows, [configure your own worker](docs/FIRST-MP3.md#windows-build) before compiling the app that uses it.

For a second pass, select a target within an existing stem, such as choir within vocals. See [supported combinations](src/studio.rs) and the [instrument chart](docs/orchestra.png).

![The choir model processes the vocal stem of a six-stem mix](docs/choir.svg)

## Development

```sh
cargo test --locked --release --test adoption
```

The [integration tests](tests/adoption.rs) check model selection, catalog coverage and CLI errors without downloading weights. For non-Rust hosts, see the [optional command-line interface](docs/API.md#command-map).

## License

[MIT](LICENSE) for StemBatch code. Workers, model weights and audio are supplied separately. Review the [model terms](MODELS.md) before downloading or distributing weights.

HTNZ Lab
