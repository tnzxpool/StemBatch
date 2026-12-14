![A mixer surrounded by strings, brass, keys and percussion](docs/orchestra.png)

# StemBatch

**Turn one recording into parts you can practise, compare and mix.** Want to learn a bass line? Listen to it on its own, then turn it down and play along. Need the backing vocals for a rehearsal? Start with the vocal track and ask for the choir.

[Try it in VoiceFollowing](https://github.com/tnzxpool/VoiceFollowing-Releases#downloads) · [Build from source](#quick-start) · [Integration guide](docs/API.md) · [Model terms](MODELS.md)

StemBatch is an open-source Rust library for audio preparation. Developers can link it directly or call its command-line tool. Musicians can use it through the VoiceFollowing app. It organizes recordings, selects compatible separation models and calls local audio engines. Each resulting track is called a **stem**. The app supplies the mixer, lyrics and stage controls.

![VoiceFollowing LIVE with a six-channel mixer and the lead vocal muted](docs/live.png)

*Rehearsal with demo material in VoiceFollowing. The singer has muted the guide vocal and kept the band at 80%. The opening illustration shows the instrument families.*

## What you can do

- **Rehearse a part.** Split a mix into vocals, drums, bass, guitar, piano and everything else. Compare the same eight bars with and without your instrument in your player.
- **Listen more closely.** Extract a snare from the drums, a saxophone from the winds or backing vocals from the vocal stem. Start with the track where you can actually hear the sound.
- **Prepare a set.** Parse artist and title lines, resolve duplicates, plan a batch, import local media, validate the output and export a VoiceFollowing collection.
- **Build another tool.** Use the Rust library or call the executable from a music app, a teaching tool or a local batch worker. The JSON catalog powers a source-aware instrument picker.

![A stereo mix splits into six tracks. Only the vocal track goes through the choir model.](docs/choir.svg)

Separation is an estimate. A quiet harmony can disappear, and cymbals can leak into the vocal track. Keep the mix, listen to the result in context and check for doubled parts before combining tracks. Specialist processing can take longer than the song.

## Which instruments?

| Starting point | What the engine can look for |
| --- | --- |
| Full mix | Four parts with SCNet. Five with the hybrid CPU profile. Six with Demucs. Each needs its own runtime and weights. |
| Vocals | Backing vocals or choir |
| Drums | Drum kit, percussion, kick, snare, toms, hi-hat, congas, tambourine, timpani |
| Guitar and keys | Guitar, acoustic guitar, electric guitar, piano |
| Strings | Bowed strings, violin, viola, cello, double bass |
| Winds | Wind section, woodwinds, flute, oboe, clarinet, bassoon, saxophone |
| Brass | Brass section, trumpet, trombone, tuba, French horn |

The catalog matches VoiceFollowing 1.1.0 RC2 with **31 specialist profiles, two base profiles and 70 valid source–target–model combinations**. SCNet is a separate prerequisite for the four- and five-part paths. A catalog entry describes a possibility. Availability depends on installed tools, weights, memory and the recording.

## Quick start

Install [Rust](https://rustup.rs/). In the source folder run the commands below. Cargo may need a connection for dependencies. The example uses no music or model weights.

```sh
cargo build --locked --release
mkdir work
cargo run --quiet --locked --release -- titles work set01 "Quartetto - Aurora" --model cpu6
cargo run --quiet --locked --release -- select work other guitar
```

The first command after setup writes a plan under `work/collections/set01`. The last lists compatible ways to extract guitar from the residual track. Expect `ready: false` in an empty workspace. [Set up the audio engines and use the API](docs/API.md).

## Inside the module

![Parser, profile selection, hardware checks, consent, weight verification and separation](docs/pipeline.svg)

The parser handles local media, text lists and supported playlist inputs. The selector checks valid routes. The host chooses a model and shows its source, terms and download size. Before processing, StemBatch checks local components and memory. It verifies downloaded assets by size and SHA-256. Individual jobs can require substantially more memory than the initial check.

| Component | Responsibility |
| --- | --- |
| [StemBatch](src/lib.rs) | Planning, profile selection, model checks, job execution, reports and export |
| [Rust Stem Separator](https://github.com/tnzxpool/rust-stem-separator) | Local Demucs and specialist audio workers |
| [VoiceFollowing](https://github.com/tnzxpool/VoiceFollowing-Releases) | Library, listening comparisons, editable setlists, mixer and live lyrics |

## What ships

The [MIT license](LICENSE) covers the project's own code. This source release contains no music, model weights, ready-made engines or private account services. Downloads of model assets require a separate explicit choice. Review [model sources, restrictions and third-party notices](MODELS.md) before using or distributing an engine or its weights.
