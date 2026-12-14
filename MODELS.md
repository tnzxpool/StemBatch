# Code, audio and model weights

The [MIT license](LICENSE) applies to the project's own code. Model weights are the learned numerical parameters an engine needs to separate audio. The YAML files in this repository describe model settings. They do not contain trained weights.

## Distribution policy

This project distributes source code and configuration only. No weights, media or external executables are bundled. Do not treat the presence of a profile, download URL, checksum or model card as permission to sublicense a checkpoint. If you cannot establish that the terms cover your intended use, leave that model disabled. In particular, check commercial use and redistribution separately. Use recordings and lyrics you have permission to process.

| Asset | What to check |
| --- | --- |
| Demucs 6 ONNX | The [export card](https://huggingface.co/HRSadeghi/demucs-onnx) lists MIT. Read the [upstream discussion about pretrained weights](https://github.com/facebookresearch/demucs/issues/327) before relying on that label for a particular use. |
| Specialist profiles | Review the [checkpoint collection](https://huggingface.co/noblebarkrr/BS-Roformer-MVSep-Mega-53-stems/tree/0677941f9cdfd891a6bc3336229244e197035327/v1) and the original model terms. This project makes no blanket grant for those weights. |
| Hybrid CPU5 | Check [guitar](https://huggingface.co/lumabeat/mvsep-mega53-guitar), bass and the separate SCNet prerequisite independently. |
| Other components | Review the matching versions of FFmpeg, ONNX Runtime, SCNet, the [separation workers](https://github.com/tnzxpool/rust-stem-separator/blob/main/THIRD_PARTY.md) and their dependencies. |

## For application developers

Read `model-catalog` and display the source, any second source, download size and author information for each model. Some references point to discussions rather than a license. Do not authorize a download by default. The CLI installer requires `--consent` for one named profile. An integrity check cannot determine usage rights.

Audio separation runs locally. Online media acquisition, model installation and optional lyric lookup can contact third parties. A local-only host should omit those operations and supply authorized files locally.

## Third-party code

The public media adapter includes work adapted from Telluride 51. Its original [MIT notice](TELLURIDE-MIT.txt) is retained. Cargo dependencies are pinned in [Cargo.lock](Cargo.lock) and retain their original licenses. Inspect `cargo metadata --locked --format-version 1` for package names, versions and license fields before redistributing binaries.
