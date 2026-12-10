# Patchwork Lab

A software synth with ten sound engines and a browser of 420 presets. It runs
as a standalone app and as a CLAP or VST3 instrument in any DAW.

![Patchwork Lab](shots/now.png)

## Engines

| Engine | What it is |
|---|---|
| Analog | Subtractive synth with a 24 dB ladder filter |
| FM | Six-operator FM, with Standard, E-Piano and Bells voicings |
| Organ, E-Piano, Piano, Strings, Vocal | Modelled keys, pads and choirs |
| Modal | Resonator for mallets, bars and bells |
| Pluck | Plucked strings |
| Drums | A full kit built from drum models |

Every sound goes through chorus, an FDN reverb and tape saturation on the master
bus.

## Download

Open the [latest release](../../releases/latest) and download the zip for your
system. Each zip holds the standalone app and both plug-ins.

| File | Where it goes |
|---|---|
| `Patchwork Lab.clap` | Linux: `~/.clap/` · Windows: `C:\Program Files\Common Files\CLAP\` · macOS: `~/Library/Audio/Plug-Ins/CLAP/` |
| `Patchwork Lab.vst3` | Linux: `~/.vst3/` · Windows: `C:\Program Files\Common Files\VST3\` · macOS: `~/Library/Audio/Plug-Ins/VST3/` |

On Linux and Windows, the VST3 loads `Patchwork Lab.clap` from the CLAP folder,
so install both files. On macOS, the VST3 has the CLAP built in.

The macOS builds are signed ad hoc rather than notarized. The first time, open
the app with right-click → Open. If a DAW refuses the plug-ins, run
`xattr -dr com.apple.quarantine` on them.

## Build from source

You need Rust (stable). On Linux you also need the ALSA and X11/Wayland
development headers.

```sh
cargo run --release                      # standalone app
cargo build --release -p patchwork_lab_plugin
# CLAP = target/release/libpatchwork_lab_plugin.so (.dll on Windows), renamed to "Patchwork Lab.clap"

cmake -S packaging/vst3 -B target/vst3 -DCMAKE_BUILD_TYPE=Release
cmake --build target/vst3 --config Release   # VST3, via clap-wrapper
```

`cargo test --release` runs the sound tests. They check that every preset
renders clean audio, that tuning is right and that CPU use stays in budget.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSES/Apache-2.0.txt),
at your option.

Parts of the sound engine are ported from permissively licensed projects:
Mutable Instruments Plaits, Google's music-synthesizer-for-android and
Airwindows. Credits and license texts are in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). The project contains no GPL
code: nih-plug's GPL VST3 export is switched off, and the VST3 is built with
clap-wrapper and the MIT-licensed VST3 SDK.
