mod airwindows;
mod app;
mod dx7;
mod plaits;
mod presets;
mod synth;

use app::App;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use eframe::egui;
use std::sync::{Arc, Mutex};
use synth::Synth;

fn start_audio() -> Result<(Arc<Mutex<Synth>>, cpal::Stream, String), String> {
    let host = cpal::default_host();
    let dev = host.default_output_device().ok_or("no output device")?;
    let cfg = dev.default_output_config().map_err(|e| e.to_string())?;
    let sr = cfg.sample_rate().0 as f32;
    let ch = cfg.channels() as usize;
    let synth = Arc::new(Mutex::new(Synth::new(sr)));
    let s2 = synth.clone();
    let err = |e| eprintln!("audio error: {e}");
    let config: cpal::StreamConfig = cfg.config();
    let stream = match cfg.sample_format() {
        cpal::SampleFormat::F32 => dev.build_output_stream(
            &config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                if let Ok(mut s) = s2.lock() {
                    s.render(data, ch);
                } else {
                    data.fill(0.0);
                }
            },
            err,
            None,
        ),
        cpal::SampleFormat::I16 => {
            let mut buf = Vec::new();
            dev.build_output_stream(
                &config,
                move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                    buf.resize(data.len(), 0.0);
                    if let Ok(mut s) = s2.lock() {
                        s.render(&mut buf, ch);
                    }
                    for (o, x) in data.iter_mut().zip(buf.iter()) {
                        *o = (x * 32767.0) as i16;
                    }
                },
                err,
                None,
            )
        }
        f => return Err(format!("unsupported sample format {f:?}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    let name = dev.name().unwrap_or_else(|_| "output".into());
    Ok((synth, stream, format!("{} · {} Hz", name, sr as u32)))
}

/// The standalone window: the shared app plus the sound card stream it plays through.
struct Standalone {
    app: App,
    _stream: Option<cpal::Stream>,
}

impl eframe::App for Standalone {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let app = &mut self.app;
        app.draw(ctx);
        // screenshot handling
        if let Some(path) = app.screenshot.clone() {
            if app.frame >= 120 && !app.shot_requested {
                app.shot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            let shot = ctx.input(|i| {
                i.raw.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None })
            });
            if let Some(img) = shot {
                let [w, h] = img.size;
                let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                if let Some(dir) = std::path::Path::new(&path).parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                if let Err(e) = image::save_buffer(&path, &bytes, w as u32, h as u32, image::ColorType::Rgba8) {
                    eprintln!("screenshot failed: {e}");
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let screenshot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1).cloned());
    let mut vp = egui::ViewportBuilder::default()
        .with_inner_size([1320.0, 820.0])
        .with_min_inner_size([1000.0, 640.0])
        .with_title("Patchwork Lab");
    if screenshot.is_some() {
        vp = vp.with_active(false);
        #[cfg(target_os = "windows")]
        {
            vp = vp.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport: vp, ..Default::default() };
    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|b| {
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    eframe::run_native(
        "Patchwork Lab",
        options,
        Box::new(move |cc| {
            App::style(&cc.egui_ctx);
            let (app, stream) = if screenshot.is_some() {
                (App::new(Arc::new(Mutex::new(Synth::new(48000.0))), "Preview (audio off)".into(), true, screenshot), None)
            } else {
                match start_audio() {
                    Ok((s, stream, desc)) => (App::new(s, desc, false, None), Some(stream)),
                    Err(e) => (App::new(Arc::new(Mutex::new(Synth::new(48000.0))), format!("No audio: {e}"), true, None), None),
                }
            };
            Ok(Box::new(Standalone { app, _stream: stream }))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use presets::{build_library, INSTRUMENTS};

    fn write_wav(path: &std::path::Path, data: &[f32], sr: u32) {
        let mut b = Vec::with_capacity(44 + data.len() * 2);
        let n = (data.len() * 2) as u32;
        b.extend_from_slice(b"RIFF"); b.extend_from_slice(&(36 + n).to_le_bytes()); b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes()); b.extend_from_slice(&1u16.to_le_bytes()); b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&sr.to_le_bytes()); b.extend_from_slice(&(sr * 4).to_le_bytes()); b.extend_from_slice(&4u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes()); b.extend_from_slice(b"data"); b.extend_from_slice(&n.to_le_bytes());
        for x in data { b.extend_from_slice(&((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); }
        std::fs::write(path, b).unwrap();
    }

    /// The demo phrase: a one-bar beat for drums, else a short melody and a held chord.
    fn phrase(patch: synth::Patch, kind: &str) -> Vec<f32> {
        let sr = 48000.0;
    let mut s = Synth::new(sr);
    s.set_patch(0, patch);
    let mut out = Vec::new();
    let step = (sr * 0.25) as usize;
    // drums: a one-bar beat; others: a short melody then a held chord
    let events: Vec<(usize, Vec<u8>, usize)> = if kind == "Drums" {
        let pat: [&[u8]; 8] = [&[36, 42], &[42], &[38, 42], &[42], &[36, 42], &[36, 42], &[38, 42], &[46]];
        (0..16).map(|i| (i * step / 2, pat[i % 8].to_vec(), step / 4)).collect()
    } else {
        let base: u8 = if kind == "Bass" { 36 } else { 60 };
        let mel = [0u8, 3, 7, 10, 12, 7];
        let mut e: Vec<(usize, Vec<u8>, usize)> = mel.iter().enumerate().map(|(i, &m)| (i * step, vec![base + m], step * 3 / 4)).collect();
        e.push((6 * step, vec![base, base + 7, base + 12, base + 15], step * 6));
        e
    };
    let total = events.iter().map(|e| e.0 + e.2).max().unwrap() + (sr * 2.0) as usize;
    let mut t = 0;
    let mut offs: Vec<(usize, Vec<u8>)> = Vec::new();
    while t < total {
        for e in events.iter().filter(|e| e.0 == t) { for &n in &e.1 { s.note_on(n, 0.85); } offs.push((t + e.2, e.1.clone())); }
        for o in offs.iter().filter(|o| o.0 == t) { for &n in &o.1 { s.note_off(n); } }
        let next = events.iter().map(|e| e.0).chain(offs.iter().map(|o| o.0)).filter(|&x| x > t).min().unwrap_or(total).min(total);
        let mut buf = vec![0.0f32; (next - t) * 2];
        s.render(&mut buf, 2);
        out.extend_from_slice(&buf);
        t = next;
    }
        out
    }

    /// Listening candidates for presets whose sound changed with the new
    /// engines: A is the current tuning, B and C are alternatives.
    /// `PL_RENDER_DIR=/some/dir cargo test --release audition -- --ignored`.
    #[test]
    #[ignore]
    fn audition() {
        let dir = std::path::PathBuf::from(std::env::var("PL_RENDER_DIR").expect("set PL_RENDER_DIR"));
        std::fs::create_dir_all(&dir).unwrap();
        let lib = build_library();
        type Tweak = fn(&mut synth::Patch);
        let fams: &[(&str, &str, &str, &str, [(&str, Tweak); 3])] = &[
            ("fm-ep", "Electric Piano", "Classic EP", "Crystal FM", [
                ("current", |_| {}),
                ("mellow: less bark, shorter tine", |p| { p.fm_index *= 0.6; p.fm_decay *= 0.7; }),
                ("bright: more bark, longer tine", |p| { p.fm_index *= 1.4; p.fm_decay *= 1.3; }),
            ]),
            ("mallets", "Keys", "Mallets", "Poly Eight", [
                ("current", |_| {}),
                ("woody marimba: darker, shorter", |p| { p.structure = 0.2; p.cutoff = 0.35; p.damping = 0.4; }),
                ("vibraphone: brighter, rings longer", |p| { p.structure = 0.3; p.cutoff = 0.6; p.damping = 0.75; }),
            ]),
            ("plucked", "Strings", "Plucked Strings", "", [
                ("current", |_| {}),
                ("nylon: darker, softer", |p| { p.cutoff = 0.4; p.damping = 0.6; }),
                ("steel: brighter, slightly stiff, longer", |p| { p.structure = 0.35; p.cutoff = 0.7; p.damping = 0.78; }),
            ]),
            ("drums", "Drums", "Drum Kit", "Beat Box", [
                ("current", |_| {}),
                ("tight: shorter, brighter", |p| { p.decay *= 0.6; p.cutoff = (p.cutoff + 0.1).min(1.0); }),
                ("big: longer, rounder", |p| { p.decay *= 1.6; p.cutoff = (p.cutoff - 0.1).max(0.3); }),
            ]),
        ];
        for (tag, kind, sub, inst, cands) in fams {
            let Some(p) = lib.iter().find(|p| p.kind == *kind && p.subtype == *sub && (inst.is_empty() || INSTRUMENTS[p.instrument].name == *inst)) else { panic!("no preset for {tag}") };
            for (k, (label, tweak)) in cands.iter().enumerate() {
                let mut patch = p.patch;
                tweak(&mut patch);
                let letter = ['A', 'B', 'C'][k];
                write_wav(&dir.join(format!("{tag}-{letter}.wav")), &phrase(patch, kind), 48000);
                println!("{tag}\t{letter}\t{label}\t{} ({:?})", p.name, patch.engine);
            }
        }
    }

    /// Render a short demo of one preset per engine/subtype to WAVs, for
    /// listening A/B comparisons. Run with
    /// `PL_RENDER_DIR=/some/dir cargo test --release render_demos -- --ignored`.
    #[test]
    #[ignore]
    fn render_demos() {
        let dir = std::path::PathBuf::from(std::env::var("PL_RENDER_DIR").expect("set PL_RENDER_DIR"));
        std::fs::create_dir_all(&dir).unwrap();
        let lib = build_library();
        let picks: &[(&str, &str, &str)] = &[
            ("Drums", "Drum Kit", "Beat Box"), ("Keys", "Bells", "Crystal FM"), ("Keys", "Mallets", "Poly Eight"), ("Strings", "Plucked Strings", ""),
            ("Keys", "Plucked Keys", ""), ("Electric Piano", "Classic EP", "Tine Piano"), ("Electric Piano", "Classic EP", "Crystal FM"),
            ("Bass", "Digital Bass", "Crystal FM"), ("Bass", "Bass Line", "Mono Ladder"), ("Bass", "Hard Bass", "Modular One"),
            ("Pad", "Classic Synth Pad", "Poly Eight"), ("Lead", "Solo Lead", "Mono Ladder"), ("Pad", "Atmosphere", "Orbit Poly"),
            ("Piano", "Acoustic Grand", "Concert Grand"), ("Organ", "Tonewheel Organ", "Wheel Organ"), ("Vocal", "Synth Choir", "Vox Choir"),
            ("Strings", "String Ensemble", "Ensemble Strings"),
        ];
        let sr = 48000.0;
        for (kind, sub, inst) in picks {
            let Some(p) = lib.iter().find(|p| p.kind == *kind && p.subtype == *sub && (inst.is_empty() || INSTRUMENTS[p.instrument].name == *inst)) else { println!("no preset for {kind}/{sub}/{inst}"); continue };
            let out = phrase(p.patch, kind);
            let fname = format!("{}-{}-{}.wav", kind, sub, INSTRUMENTS[p.instrument].name).replace(' ', "_").replace('&', "and");
            write_wav(&dir.join(fname), &out, sr as u32);
            println!("{} -> {} ({})", p.name, sub, INSTRUMENTS[p.instrument].name);
        }
    }

    /// Worst case load: both parts layered, all voices sounding on a heavy
    /// analog patch with every effect on. Must render well under real time.
    #[test]
    fn renders_faster_than_real_time() {
        let lib = build_library();
        let heavy = lib.iter().filter(|p| p.patch.unison >= 3 && p.patch.poles4).next().unwrap_or(&lib[0]);
        let mut s = Synth::new(48000.0);
        let mut patch = heavy.patch;
        patch.chorus = 0.6; patch.delay = 0.4; patch.reverb = 0.6;
        s.set_patch(0, patch);
        s.set_patch(1, patch);
        s.parts[1].enabled = true;
        for n in 48..64u8 { s.note_on(n, 0.8); }
        let secs = 3.0;
        let mut buf = vec![0.0f32; (48000.0 * secs) as usize * 2];
        let t0 = std::time::Instant::now();
        s.render(&mut buf, 2);
        let load = t0.elapsed().as_secs_f32() / secs;
        println!("worst-case CPU load: {:.1}% of one core", load * 100.0);
        assert!(load < 0.5, "too slow: {:.0}% of real time", load * 100.0);

        // six-operator FM electric piano, both parts, 16 notes each
        let ep = lib.iter().find(|p| p.patch.engine == synth::EngineKind::Fm && p.patch.fm_voicing == 1).expect("an FM EP preset");
        let mut s = Synth::new(48000.0);
        let mut patch = ep.patch;
        patch.chorus = 0.6; patch.delay = 0.4; patch.reverb = 0.6;
        s.set_patch(0, patch);
        s.set_patch(1, patch);
        s.parts[1].enabled = true;
        for n in 48..64u8 { s.note_on(n, 0.8); }
        let t0 = std::time::Instant::now();
        s.render(&mut buf, 2);
        let load = t0.elapsed().as_secs_f32() / secs;
        println!("worst-case FM CPU load: {:.1}% of one core", load * 100.0);
        assert!(load < 0.5, "FM too slow: {:.0}% of real time", load * 100.0);
    }

    /// Play a chord on every preset and check the output is clean and audible.
    #[test]
    fn every_preset_sounds_clean() {
        let lib = build_library();
        let mut bad = Vec::new();
        let mut quiet = Vec::new();
        for (i, p) in lib.iter().enumerate() {
            let mut s = Synth::new(48000.0);
            s.set_patch(0, p.patch);
            let notes: &[u8] = if p.kind == "Drums" { &[36, 38, 42] } else { &[48, 55, 60, 64] };
            for &n in notes {
                s.note_on(n, 0.8);
            }
            let mut buf = vec![0.0f32; 48000 * 2];
            s.render(&mut buf, 2);
            for &n in notes {
                s.note_off(n);
            }
            let mut tail = vec![0.0f32; 24000 * 2];
            s.render(&mut tail, 2);
            let all: Vec<f32> = buf.iter().chain(tail.iter()).copied().collect();
            if all.iter().any(|x| !x.is_finite()) {
                bad.push(format!("{} ({}) non-finite", p.name, i));
                continue;
            }
            let peak = all.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
            let rms = (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt();
            if peak > 0.999 {
                bad.push(format!("{} ({} {}) clips peak {peak:.3}", p.name, p.kind, p.subtype));
            }
            if rms < 0.01 {
                quiet.push(format!("{} ({} {} on {}) rms {rms:.4}", p.name, p.kind, p.subtype, INSTRUMENTS[p.instrument].name));
            }
        }
        println!("{} presets; quiet: {}", lib.len(), quiet.len());
        for q in &quiet {
            println!("QUIET {q}");
        }
        assert!(bad.is_empty(), "{:#?}", bad);
        assert!(quiet.is_empty(), "{:#?}", quiet);
    }
}
