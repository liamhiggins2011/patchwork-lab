# Third-party notices

Patchwork Lab's sound engine includes code translated from the projects below.
All of them use permissive licenses (MIT or Apache-2.0). **No GPL or LGPL code
is included**, and the GPL projects Surge and Dexed were deliberately not used,
not even as reference. nih-plug's own VST3 export is switched off because it
depends on the GPL-3 `vst3-sys` crate; the VST3 is made by clap-wrapper instead.

| Component | Our file | Upstream | License |
|---|---|---|---|
| Analog bass drum, analog snare drum, both hi-hat models, band-limited oscillator, modal resonator and string models (Plaits). Toms, rimshot, crash and ride reuse these models with other settings; the clap and cowbell are Patchwork Lab's own designs built from the ported parts | `src/plaits.rs` | https://github.com/pichenettes/eurorack (`plaits/dsp/`) | MIT |
| DSP helpers used by those models (stmlib) | `src/plaits.rs` | https://github.com/pichenettes/stmlib (`dsp/`) | MIT |
| Six-operator FM engine (algorithms, operator, envelope, level scaling) | `src/dx7.rs` | https://github.com/google/music-synthesizer-for-android | Apache-2.0 |
| Tape saturation | `src/airwindows.rs` | https://github.com/airwindows/airwindows (`plugins/LinuxVST/src/Tape`) | MIT |
| Ladder filter, FDN reverb, chorus | Cargo dependency `fundsp` | https://github.com/SamiPerttu/fundsp | MIT OR Apache-2.0 |
| Plug-in framework (CLAP export, egui editor), built **without** its VST3 feature | `plugin/` dependency `nih_plug`, `nih_plug_egui` | https://github.com/robbert-vdh/nih-plug | ISC |
| VST3 (and macOS AU) wrapper around the CLAP | `packaging/vst3` (downloaded at build time) | https://github.com/free-audio/clap-wrapper | MIT |
| VST3 SDK, used by clap-wrapper | downloaded at build time | https://github.com/steinbergmedia/vst3sdk | MIT (since VST 3.8) |
| CLAP headers | downloaded at build time | https://github.com/free-audio/clap | MIT |

Each translated file says at the top what it was ported from and what was
changed. Nothing here is an official release of, or endorsed by, any of these
projects.

---

## Mutable Instruments Plaits and stmlib (MIT)

Copyright 2012, 2014, 2016 Emilie Gillet.

Author: Emilie Gillet (emilie.o.gillet@gmail.com)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

## music-synthesizer-for-android (Apache-2.0)

Copyright 2012 Google Inc.

Licensed under the Apache License, Version 2.0 (the "License"); you may not
use these files except in compliance with the License. A copy of the License
is in `LICENSES/Apache-2.0.txt`, or at http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS, WITHOUT
WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied. See the
License for the specific language governing permissions and limitations under
the License.

Modifications: translated from C++ to Rust; oscillators in floating point
instead of fixed-point tables; per-sample gain interpolation; envelope clock
rescaled to the host sample rate; patches generated from Patchwork Lab's own
parameters instead of DX7 sysex data. See the header of `src/dx7.rs`.

## Airwindows Tape (MIT)

Copyright (c) 2016, 2018 Chris Johnson (airwindows)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## fundsp (MIT OR Apache-2.0)

Used unmodified as a Cargo dependency (`default-features = false,
features = ["std"]`). Its license files ship with the crate source.
