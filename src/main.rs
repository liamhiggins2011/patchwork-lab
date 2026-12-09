mod presets;
mod airwindows;
mod dx7;
mod plaits;
mod synth;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use presets::{build_library, subtypes, Preset, CHARACTERISTICS, FAMILIES, GENRES, INSTRUMENTS, STYLES, TYPES};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use synth::{EngineKind, Patch, Synth};

const ACCENT: Color32 = Color32::from_rgb(255, 140, 50);
const BG0: Color32 = Color32::from_rgb(22, 23, 26);
const BG1: Color32 = Color32::from_rgb(32, 33, 37);
const BG2: Color32 = Color32::from_rgb(44, 46, 51);
const TEXT_DIM: Color32 = Color32::from_rgb(150, 152, 160);
/// Arc colour for every sound-parameter knob; orange is kept for macros and levels.
const KNOB: Color32 = Color32::from_rgb(175, 180, 192);

const MACRO_NAMES: [&str; 4] = ["Brightness", "Timbre", "Time", "Movement"];
const MACRO_HINTS: [&str; 4] = ["opens or closes the tone", "reshapes the character of the sound", "stretches or shortens the envelopes", "adds modulation and motion"];

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Explore,
    Studio,
    Playlists,
}

#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Single,
    Split,
    Layer,
}

#[derive(PartialEq, Clone, Copy)]
enum SortCol {
    Name,
    Type,
    Instrument,
    Designer,
}

struct App {
    deleted_playlist: Option<(usize, (String, Vec<usize>))>,
    synth: Arc<Mutex<Synth>>,
    _stream: Option<cpal::Stream>,
    audio_status: String,
    library: Vec<Preset>,
    favorites: HashSet<usize>,
    tab: Tab,
    mode: Mode,
    split_point: u8,
    cur_part: usize,
    part_preset: [usize; 2],
    part_patch: [Patch; 2],
    macros: [[f32; 4]; 2],
    part_vol: [f32; 2],
    part_transpose: [i8; 2],
    search: String,
    f_types: HashSet<&'static str>,
    f_inst: HashSet<usize>,
    f_styles: HashSet<&'static str>,
    f_subtypes: HashSet<&'static str>,
    tag_tab: usize,
    fav_only: bool,
    sort: SortCol,
    sort_asc: bool,
    octave: i32,
    mouse_note: Option<u8>,
    held: HashSet<u8>,
    computer_held: HashSet<egui::Key>,
    bend: f32,
    modwheel: f32,
    master: f32,
    frame: u64,
    screenshot: Option<String>,
    shot_requested: bool,
    scope: Vec<f32>,
    level: f32,
    voices: usize,
    scratch: Vec<f32>,
    playlists: Vec<(String, Vec<usize>)>,
    cur_playlist: usize,
    new_pl_name: String,
    save_name: String,
    f_bank: Option<bool>,
}

impl App {
    fn new(screenshot: Option<String>) -> Self {
        let library = build_library();
        let (synth, stream, status) = if screenshot.is_some() {
            (Arc::new(Mutex::new(Synth::new(48000.0))), None, "Preview (audio off)".to_string())
        } else {
            match start_audio() {
                Ok((s, st, desc)) => (s, Some(st), desc),
                Err(e) => (Arc::new(Mutex::new(Synth::new(48000.0))), None, format!("No audio: {e}")),
            }
        };
        let first = library.iter().position(|p| p.kind == "Pad").unwrap_or(0);
        let second = library.iter().position(|p| p.kind == "Bass").unwrap_or(0);
        let mut app = App {
            deleted_playlist: None,
            synth,
            _stream: stream,
            audio_status: status,
            favorites: HashSet::new(),
            tab: Tab::Explore,
            mode: Mode::Single,
            split_point: 60,
            cur_part: 0,
            part_preset: [first, second],
            part_patch: [library[first].patch, library[second].patch],
            macros: [[0.5; 4]; 2],
            part_vol: [0.8, 0.8],
            part_transpose: [0, 0],
            library,
            search: String::new(),
            f_types: HashSet::new(),
            f_inst: HashSet::new(),
            f_styles: HashSet::new(),
            f_subtypes: HashSet::new(),
            tag_tab: 0,
            fav_only: false,
            sort: SortCol::Name,
            sort_asc: true,
            octave: 0,
            mouse_note: None,
            held: HashSet::new(),
            computer_held: HashSet::new(),
            bend: 0.0,
            modwheel: 0.0,
            master: 0.8,
            frame: 0,
            shot_requested: false,
            scope: vec![0.0; 1024],
            level: 0.0,
            voices: 0,
            scratch: vec![0.0; 1600],
            screenshot,
            playlists: Vec::new(),
            cur_playlist: 0,
            new_pl_name: String::new(),
            save_name: String::new(),
            f_bank: None,
        };
        app.favorites.insert(first);
        let pads: Vec<usize> = (0..app.library.len()).filter(|&i| i % 17 == 3).take(6).collect();
        app.playlists.push(("Friday Gig".into(), pads));
        app.push_part(0);
        app.push_part(1);
        app.push_mode();
        if app.screenshot.is_some() {
            // PL_SHOT_STUDIO=<engine name, e.g. Fm>: open that engine's first preset in Studio
            if let Ok(want) = std::env::var("PL_SHOT_STUDIO") {
                if let Some(i) = app.library.iter().position(|p| format!("{:?}", p.patch.engine) == want) {
                    app.load_preset(i);
                    app.tab = Tab::Studio;
                }
            }
            for n in [48u8, 55, 60, 64, 67] {
                app.note_on(n, 0.8);
            }
        }
        app
    }

    fn push_part(&mut self, i: usize) {
        let mut s = self.synth.lock().unwrap();
        s.set_patch(i, self.part_patch[i]);
        s.set_macros(i, self.macros[i]);
        s.parts[i].volume = self.part_vol[i];
        s.parts[i].transpose = self.part_transpose[i];
    }

    fn push_mode(&mut self) {
        let mut s = self.synth.lock().unwrap();
        s.all_notes_off();
        match self.mode {
            Mode::Single => {
                s.parts[0].enabled = true;
                s.parts[1].enabled = false;
                s.parts[0].lo = 0;
                s.parts[0].hi = 127;
            }
            Mode::Layer => {
                for p in s.parts.iter_mut() {
                    p.enabled = true;
                    p.lo = 0;
                    p.hi = 127;
                }
            }
            Mode::Split => {
                s.parts[0].enabled = true;
                s.parts[1].enabled = true;
                s.parts[1].lo = 0;
                s.parts[1].hi = self.split_point - 1;
                s.parts[0].lo = self.split_point;
                s.parts[0].hi = 127;
            }
        }
        drop(s);
        self.held.clear();
        if self.mode == Mode::Single {
            self.cur_part = 0;
        }
    }

    fn load_preset(&mut self, idx: usize) {
        let part = self.cur_part;
        self.part_preset[part] = idx;
        self.part_patch[part] = self.library[idx].patch;
        self.macros[part] = [0.5; 4];
        self.push_part(part);
    }

    fn note_on(&mut self, n: u8, vel: f32) {
        if self.held.insert(n) {
            self.synth.lock().unwrap().note_on(n, vel);
        }
    }
    fn note_off(&mut self, n: u8) {
        if self.held.remove(&n) {
            self.synth.lock().unwrap().note_off(n);
        }
    }

    fn filtered(&self) -> Vec<usize> {
        let q = self.search.to_lowercase();
        let mut v: Vec<usize> = (0..self.library.len())
            .filter(|&i| {
                let p = &self.library[i];
                (q.is_empty()
                    || p.name.to_lowercase().contains(&q)
                    || p.kind.to_lowercase().contains(&q)
                    || p.subtype.to_lowercase().contains(&q)
                    || INSTRUMENTS[p.instrument].name.to_lowercase().contains(&q))
                    && (self.f_types.is_empty() || self.f_types.contains(p.kind))
                    && (self.f_inst.is_empty() || self.f_inst.contains(&p.instrument))
                    && (self.f_subtypes.is_empty() || self.f_subtypes.contains(p.subtype) || !subtypes(p.kind).iter().any(|s| self.f_subtypes.contains(s)))
                    && self.f_styles.iter().all(|s| p.has_tag(s))
                    && (!self.fav_only || self.favorites.contains(&i))
                    && self.f_bank.map(|u| p.user == u).unwrap_or(true)
            })
            .collect();
        let lib = &self.library;
        v.sort_by(|&a, &b| {
            let (a, b) = (&lib[a], &lib[b]);
            let o = match self.sort {
                SortCol::Name => a.name.cmp(&b.name),
                SortCol::Type => a.kind.cmp(b.kind).then(a.name.cmp(&b.name)),
                SortCol::Instrument => INSTRUMENTS[a.instrument].name.cmp(INSTRUMENTS[b.instrument].name).then(a.name.cmp(&b.name)),
                SortCol::Designer => a.designer.cmp(b.designer).then(a.name.cmp(&b.name)),
            };
            if self.sort_asc { o } else { o.reverse() }
        });
        v
    }

    fn step_preset(&mut self, dir: i32) {
        let list = self.filtered();
        if list.is_empty() {
            return;
        }
        let cur = self.part_preset[self.cur_part];
        let pos = list.iter().position(|&i| i == cur).map(|p| p as i32).unwrap_or(-1);
        let np = (pos + dir).rem_euclid(list.len() as i32) as usize;
        self.load_preset(list[np]);
    }

    fn handle_computer_keys(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        use egui::Key::*;
        let map = [(A, 0), (W, 1), (S, 2), (E, 3), (D, 4), (F, 5), (T, 6), (G, 7), (Y, 8), (H, 9), (U, 10), (J, 11), (K, 12), (O, 13), (L, 14)];
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            if let egui::Event::Key { key, pressed, repeat, .. } = ev {
                if repeat {
                    continue;
                }
                if pressed && key == Z {
                    self.octave = (self.octave - 1).max(-3);
                }
                if pressed && key == X {
                    self.octave = (self.octave + 1).min(3);
                }
                if pressed && key == ArrowRight {
                    self.step_preset(1);
                }
                if pressed && key == ArrowLeft {
                    self.step_preset(-1);
                }
                if let Some(&(_, off)) = map.iter().find(|(k, _)| *k == key) {
                    let n = (60 + self.octave * 12 + off).clamp(0, 127) as u8;
                    if pressed {
                        if self.computer_held.insert(key) {
                            self.note_on(n, 0.8);
                        }
                    } else if self.computer_held.remove(&key) {
                        self.note_off(n);
                    }
                }
            }
        }
    }
}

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

// ---------- widgets ----------

fn knob(ui: &mut egui::Ui, value: &mut f32, label: &str, size: f32, color: Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(size + 14.0, size + 18.0), Sense::click_and_drag());
    let mut changed = false;
    if resp.dragged() {
        let d = resp.drag_delta();
        *value = (*value - d.y * 0.005 + d.x * 0.002).clamp(0.0, 1.0);
        changed = true;
    }
    if resp.double_clicked() {
        *value = 0.5;
        changed = true;
    }
    let c = Pos2::new(rect.center().x, rect.top() + size / 2.0 + 2.0);
    let r = size / 2.0 - 2.0;
    let p = ui.painter();
    p.circle_filled(c, r, Color32::from_rgb(28, 29, 32));
    let start = std::f32::consts::PI * 0.75;
    let sweep = std::f32::consts::PI * 1.5;
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        let n = 32;
        (0..=n)
            .map(|i| {
                let a = from + (to - from) * i as f32 / n as f32;
                c + Vec2::new(a.cos(), a.sin()) * (r + 1.0)
            })
            .collect()
    };
    p.add(egui::Shape::line(arc(start, start + sweep), Stroke::new(3.0, BG2)));
    p.add(egui::Shape::line(arc(start, start + sweep * *value), Stroke::new(3.0, color)));
    p.circle_filled(c, r * 0.72, Color32::from_rgb(58, 60, 66));
    let a = start + sweep * *value;
    p.line_segment([c + Vec2::new(a.cos(), a.sin()) * r * 0.2, c + Vec2::new(a.cos(), a.sin()) * r * 0.68], Stroke::new(2.0, Color32::WHITE));
    let txt = if resp.dragged() || resp.hovered() { format!("{:.0}%", *value * 100.0) } else { label.to_string() };
    p.text(Pos2::new(rect.center().x, rect.bottom() - 7.0), egui::Align2::CENTER_CENTER, txt, egui::FontId::proportional(11.0), TEXT_DIM);
    let hint = MACRO_NAMES.iter().position(|m| *m == label).map(|i| format!(": {}", MACRO_HINTS[i])).unwrap_or_default();
    resp.on_hover_text(format!("{label}{hint} — drag up/down, double-click to reset"));
    changed
}

fn chip(ui: &mut egui::Ui, on: bool, text: &str) -> bool {
    let t = egui::RichText::new(text).size(12.0).color(if on { Color32::BLACK } else { Color32::from_gray(210) });
    let b = egui::Button::new(t).fill(if on { ACCENT } else { BG2 }).corner_radius(10.0);
    ui.add(b).clicked()
}

fn note_name(n: u8) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", N[(n % 12) as usize], n as i32 / 12 - 1)
}

fn paint_art(painter: &egui::Painter, rect: Rect, inst: usize) {
    let ins = &INSTRUMENTS[inst];
    let c1: Color32 = egui::ecolor::Hsva::new(ins.hue, 0.65, 0.55, 1.0).into();
    let c2: Color32 = egui::ecolor::Hsva::new((ins.hue + 0.12) % 1.0, 0.7, 0.18, 1.0).into();
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), c1);
    mesh.colored_vertex(rect.right_top(), c1);
    mesh.colored_vertex(rect.right_bottom(), c2);
    mesh.colored_vertex(rect.left_bottom(), c2);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
    // stylised instrument body
    let body = Rect::from_center_size(rect.center() + Vec2::new(0.0, 6.0), Vec2::new(rect.width() * 0.8, rect.height() * 0.5));
    painter.rect_filled(body.translate(Vec2::new(3.0, 4.0)), 6.0, Color32::from_black_alpha(90));
    painter.rect_filled(body, 6.0, Color32::from_rgb(30, 30, 34));
    let top = Rect::from_min_max(body.min, Pos2::new(body.max.x, body.min.y + body.height() * 0.5));
    painter.rect_filled(top.shrink(4.0), 3.0, egui::ecolor::Hsva::new(ins.hue, 0.35, 0.35, 1.0));
    match ins.engine {
        EngineKind::Organ => {
            for i in 0..9 {
                let x = top.left() + 12.0 + i as f32 * (top.width() - 24.0) / 8.0;
                let h = [0.8, 0.8, 0.8, 0.3, 0.5, 0.2, 0.4, 0.2, 0.6][i] * (top.height() - 12.0);
                let col = if i < 2 { Color32::from_rgb(140, 70, 50) } else if i % 2 == 0 { Color32::WHITE } else { Color32::from_gray(30) };
                painter.rect_filled(Rect::from_min_size(Pos2::new(x - 3.0, top.top() + 6.0), Vec2::new(6.0, h)), 1.0, col);
            }
        }
        _ => {
            let n = 6;
            for i in 0..n {
                let x = top.left() + 14.0 + i as f32 * (top.width() - 28.0) / (n - 1) as f32;
                painter.circle_filled(Pos2::new(x, top.center().y), 5.0, Color32::from_gray(20));
                painter.circle_stroke(Pos2::new(x, top.center().y), 5.0, Stroke::new(1.0, Color32::from_gray(200)));
            }
        }
    }
    let keys = Rect::from_min_max(Pos2::new(body.min.x + 6.0, top.max.y + 4.0), body.max - Vec2::splat(5.0));
    painter.rect_filled(keys, 1.0, Color32::from_gray(235));
    let wn = 21;
    let kw = keys.width() / wn as f32;
    for i in 1..wn {
        let x = keys.left() + i as f32 * kw;
        painter.line_segment([Pos2::new(x, keys.top()), Pos2::new(x, keys.bottom())], Stroke::new(1.0, Color32::from_gray(150)));
    }
    for i in 0..wn {
        if [0, 1, 3, 4, 5].contains(&(i % 7)) && i < wn - 1 {
            let x = keys.left() + (i + 1) as f32 * kw - kw * 0.3;
            painter.rect_filled(Rect::from_min_size(Pos2::new(x, keys.top()), Vec2::new(kw * 0.6, keys.height() * 0.6)), 0.0, Color32::from_gray(25));
        }
    }
}

impl App {
    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top")
            .exact_height(52.0)
            .frame(egui::Frame::default().fill(BG0).inner_margin(egui::Margin::symmetric(12, 8)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(egui::RichText::new("PATCHWORK LAB").strong().size(17.0).color(ACCENT));
                    ui.add_space(14.0);
                    for (t, name) in [(Tab::Explore, "Explore"), (Tab::Studio, "Studio"), (Tab::Playlists, "Playlists")] {
                        let on = self.tab == t;
                        let txt = egui::RichText::new(name).size(14.0).color(if on { Color32::WHITE } else { TEXT_DIM });
                        if ui.add(egui::Button::new(txt).fill(if on { BG2 } else { Color32::TRANSPARENT })).clicked() {
                            self.tab = t;
                        }
                    }
                    ui.add_space(20.0);
                    // preset display
                    let part = self.cur_part;
                    let idx = self.part_preset[part];
                    egui::Frame::default().fill(Color32::from_rgb(12, 12, 14)).corner_radius(6.0).inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                        ui.set_width(380.0);
                        ui.horizontal(|ui| {
                            if ui.button("◀").clicked() {
                                self.step_preset(-1);
                            }
                            let fav = self.favorites.contains(&idx);
                            if ui.add(egui::Button::new(egui::RichText::new(if fav { "♥" } else { "♡" }).color(if fav { ACCENT } else { TEXT_DIM })).frame(false)).clicked() {
                                if fav { self.favorites.remove(&idx); } else { self.favorites.insert(idx); }
                            }
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                let p = &self.library[idx];
                                ui.label(egui::RichText::new(&p.name).strong().size(14.0).color(Color32::WHITE));
                                ui.label(egui::RichText::new(format!("Part {} · {} · {}", part + 1, p.kind, INSTRUMENTS[p.instrument].name)).size(10.5).color(TEXT_DIM));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("▶").clicked() {
                                    self.step_preset(1);
                                }
                            });
                        });
                    });
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new("Mode").color(TEXT_DIM));
                    for (m, name) in [(Mode::Single, "Single"), (Mode::Split, "Split"), (Mode::Layer, "Layer")] {
                        if chip(ui, self.mode == m, name) && self.mode != m {
                            self.mode = m;
                            self.push_mode();
                        }
                    }
                    if self.mode != Mode::Single {
                        ui.add_space(8.0);
                        for p in 0..2 {
                            if chip(ui, self.cur_part == p, &format!("Part {}", p + 1)) {
                                self.cur_part = p;
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut m = self.master;
                        if knob(ui, &mut m, "Master", 26.0, ACCENT) {
                            self.master = m;
                            self.synth.lock().unwrap().master = m;
                        }
                        // level meter
                        let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 34.0), Sense::hover());
                        ui.painter().rect_filled(r, 2.0, BG2);
                        let h = (self.level.min(1.0)) * r.height();
                        let col = if self.level > 0.95 { Color32::RED } else { Color32::from_rgb(90, 220, 120) };
                        ui.painter().rect_filled(Rect::from_min_max(Pos2::new(r.left(), r.bottom() - h), r.max), 2.0, col);
                        ui.label(egui::RichText::new(format!("{} voices\n{}", self.voices, self.audio_status)).size(10.0).color(TEXT_DIM));
                    });
                });
            });
    }

    fn filters_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("filters")
            .exact_width(236.0)
            .frame(egui::Frame::default().fill(BG1).inner_margin(egui::Margin::same(12)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search sounds").desired_width(f32::INFINITY));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if chip(ui, self.fav_only, "♥ Favorites") {
                            self.fav_only = !self.fav_only;
                        }
                        if ui.small_button("Clear all").clicked() {
                            self.f_types.clear();
                            self.f_inst.clear();
                            self.f_styles.clear();
                            self.f_subtypes.clear();
                            self.search.clear();
                            self.fav_only = false;
                        }
                    });
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("SOUND BANKS").size(11.0).strong().color(TEXT_DIM));
                    ui.horizontal_wrapped(|ui| {
                        for (v, n) in [(None, "All"), (Some(false), "Factory"), (Some(true), "My Sounds")] {
                            if chip(ui, self.f_bank == v, n) { self.f_bank = v; }
                        }
                    });
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("TYPES").size(11.0).strong().color(TEXT_DIM));
                    ui.horizontal_wrapped(|ui| {
                        for (t, _) in TYPES {
                            let on = self.f_types.contains(t);
                            if chip(ui, on, t) {
                                if on {
                                    self.f_types.remove(t);
                                    for s in subtypes(t) { self.f_subtypes.remove(s); }
                                } else {
                                    self.f_types.insert(t);
                                }
                            }
                        }
                    });
                    let open: Vec<&'static str> = TYPES.iter().filter(|t| self.f_types.contains(t.0)).map(|t| t.0).collect();
                    for t in open {
                        ui.label(egui::RichText::new(format!("{} subtypes", t)).size(10.0).color(TEXT_DIM));
                        ui.horizontal_wrapped(|ui| {
                            for s in subtypes(t) {
                                let on = self.f_subtypes.contains(s);
                                let txt = egui::RichText::new(*s).size(11.0).color(if on { Color32::BLACK } else { Color32::from_gray(190) });
                                if ui.add(egui::Button::new(txt).fill(if on { Color32::from_rgb(255, 190, 120) } else { BG0 }).corner_radius(8.0)).clicked() {
                                    if on { self.f_subtypes.remove(s); } else { self.f_subtypes.insert(s); }
                                }
                            }
                        });
                    }
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("INSTRUMENTS").size(11.0).strong().color(TEXT_DIM));
                    for fam in FAMILIES {
                    ui.label(egui::RichText::new(*fam).size(10.5).italics().color(Color32::from_gray(120)));
                    for (i, ins) in INSTRUMENTS.iter().enumerate() {
                        if ins.family != *fam { continue; }
                        let on = self.f_inst.contains(&i);
                        let n = self.library.iter().filter(|p| p.instrument == i).count();
                        let txt = egui::RichText::new(format!("{}  ({})", ins.name, n)).color(if on { ACCENT } else { Color32::from_gray(215) });
                        if ui.selectable_label(on, txt).clicked() {
                            if on { self.f_inst.remove(&i); } else { self.f_inst.insert(i); }
                        }
                    }
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        for (k, n) in ["STYLES", "GENRES", "CHARACTERISTICS"].iter().enumerate() {
                            let on = self.tag_tab == k;
                            if ui.add(egui::Button::new(egui::RichText::new(*n).size(10.5).strong().color(if on { ACCENT } else { TEXT_DIM })).frame(false)).clicked() {
                                self.tag_tab = k;
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        let list: &[&'static str] = match self.tag_tab { 0 => STYLES, 1 => GENRES, _ => CHARACTERISTICS };
                        for s in list {
                            let on = self.f_styles.contains(s);
                            if chip(ui, on, s) {
                                if on { self.f_styles.remove(s); } else { self.f_styles.insert(s); }
                            }
                        }
                    });
                });
            });
    }

    fn info_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("info")
            .exact_width(270.0)
            .frame(egui::Frame::default().fill(BG1).inner_margin(egui::Margin::same(12)))
            .show(ctx, |ui| {
                let idx = self.part_preset[self.cur_part];
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 150.0), Sense::hover());
                paint_art(ui.painter(), rect, self.library[idx].instrument);
                ui.add_space(8.0);
                let p = &self.library[idx];
                let ins = &INSTRUMENTS[p.instrument];
                ui.label(egui::RichText::new(&p.name).size(18.0).strong().color(Color32::WHITE));
                ui.label(egui::RichText::new(format!("{} · {} · {}", p.kind, p.subtype, ins.name)).color(ACCENT));
                ui.label(egui::RichText::new(format!("Designer: {}", p.designer)).size(11.0).color(TEXT_DIM));
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for s in &p.styles {
                        ui.label(egui::RichText::new(*s).size(11.0).background_color(BG2).color(Color32::from_gray(220)));
                    }
                    for s in &p.genres {
                        ui.label(egui::RichText::new(*s).size(11.0).background_color(Color32::from_rgb(40, 55, 75)).color(Color32::from_gray(220)));
                    }
                    for s in &p.chars {
                        ui.label(egui::RichText::new(*s).size(11.0).background_color(Color32::from_rgb(55, 45, 70)).color(Color32::from_gray(220)));
                    }
                });
                ui.add_space(6.0);
                ui.label(egui::RichText::new(&p.description).size(12.0).color(Color32::from_gray(200)));
                ui.add_space(8.0);
                ui.separator();
                ui.label(egui::RichText::new("ABOUT THE INSTRUMENT").size(11.0).strong().color(TEXT_DIM));
                ui.label(egui::RichText::new(ins.blurb).size(12.0).color(Color32::from_gray(190)));
                ui.add_space(8.0);
                ui.separator();
                ui.label(egui::RichText::new("SAVE YOUR EDIT").size(11.0).strong().color(TEXT_DIM));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.save_name).hint_text("New sound name").desired_width(150.0));
                    if ui.button("Save").clicked() {
                        self.save_user_preset();
                    }
                });
                if !self.playlists.is_empty() {
                    let pl = self.cur_playlist.min(self.playlists.len() - 1);
                    if ui.button(format!("+ Add to playlist \"{}\"", self.playlists[pl].0)).clicked() {
                        self.playlists[pl].1.push(idx);
                    }
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Tip: play with A–L keys, Z/X change octave, Left/Right arrows browse sounds.").size(11.0).italics().color(TEXT_DIM));
            });
    }

    fn preset_list(&mut self, ui: &mut egui::Ui) {
        let list = self.filtered();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("{} sounds", list.len())).strong());
            ui.label(egui::RichText::new(format!("— loading into Part {}", self.cur_part + 1)).color(TEXT_DIM));
        });
        ui.add_space(4.0);
        let w = ui.available_width();
        let cols = [28.0, w * 0.27, w * 0.30, w * 0.2, w * 0.15];
        let xs: Vec<f32> = cols.iter().scan(0.0, |acc, c| { let x = *acc; *acc += c; Some(x) }).collect();
        // header
        let (hr, _) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::hover());
        ui.painter().rect_filled(hr, 3.0, BG2);
        let heads = [(SortCol::Name, "NAME"), (SortCol::Type, "TYPE"), (SortCol::Instrument, "INSTRUMENT"), (SortCol::Designer, "DESIGNER")];
        for (k, (col, name)) in heads.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(hr.left() + xs[k + 1], hr.top()), Vec2::new(cols[k + 1], 22.0));
            let resp = ui.interact(r, ui.id().with(("hdr", k)), Sense::click());
            let arrow = if self.sort == *col { if self.sort_asc { " ^" } else { " v" } } else { "" };
            ui.painter().text(r.left_center() + Vec2::new(6.0, 0.0), egui::Align2::LEFT_CENTER, format!("{name}{arrow}"), egui::FontId::proportional(11.0), if resp.hovered() { Color32::WHITE } else { TEXT_DIM });
            if resp.clicked() {
                if self.sort == *col { self.sort_asc = !self.sort_asc; } else { self.sort = *col; self.sort_asc = true; }
            }
        }
        let row_h = 26.0;
        let cur = self.part_preset[self.cur_part];
        let mut load = None;
        let mut toggle_fav = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, row_h, list.len(), |ui, range| {
            for ri in range {
                let i = list[ri];
                let p = &self.library[i];
                let (r, resp) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::click());
                let selected = i == cur;
                let bg = if selected { Color32::from_rgb(70, 48, 30) } else if resp.hovered() { BG2 } else if ri % 2 == 0 { BG1 } else { Color32::from_rgb(36, 37, 41) };
                ui.painter().rect_filled(r, 2.0, bg);
                if selected {
                    ui.painter().rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, row_h)), 0.0, ACCENT);
                }
                let fav = self.favorites.contains(&i);
                ui.painter().text(r.left_center() + Vec2::new(12.0, 0.0), egui::Align2::CENTER_CENTER, if fav { "♥" } else { "♡" }, egui::FontId::proportional(13.0), if fav { ACCENT } else { Color32::from_gray(90) });
                let ty = format!("{} · {}", p.kind, p.subtype);
                let vals = [p.name.as_str(), ty.as_str(), INSTRUMENTS[p.instrument].name, p.designer];
                for (k, v) in vals.iter().enumerate() {
                    let col = if k == 0 { Color32::WHITE } else { Color32::from_gray(185) };
                    ui.painter().text(Pos2::new(r.left() + xs[k + 1] + 6.0, r.center().y), egui::Align2::LEFT_CENTER, *v, egui::FontId::proportional(if k == 0 { 13.0 } else { 12.0 }), col);
                }
                if resp.clicked() {
                    let x = resp.interact_pointer_pos().map(|p| p.x - r.left()).unwrap_or(100.0);
                    if x < 26.0 { toggle_fav = Some(i); } else { load = Some(i); }
                }
            }
        });
        if let Some(i) = toggle_fav {
            if !self.favorites.remove(&i) { self.favorites.insert(i); }
        }
        if let Some(i) = load {
            self.load_preset(i);
        }
    }

    fn save_user_preset(&mut self) {
        let part = self.cur_part;
        let src = &self.library[self.part_preset[part]];
        let name = if self.save_name.trim().is_empty() { format!("{} (edit)", src.name) } else { self.save_name.trim().to_string() };
        let mut patch = synth::apply_macros(&self.part_patch[part], self.macros[part]);
        patch.engine = self.part_patch[part].engine;
        let p = Preset {
            name,
            kind: src.kind,
            instrument: src.instrument,
            designer: "Me",
            styles: src.styles.clone(),
            subtype: src.subtype,
            genres: src.genres.clone(),
            chars: src.chars.clone(),
            patch,
            description: format!("Your own version of {}.", src.name),
            user: true,
        };
        self.library.push(p);
        let idx = self.library.len() - 1;
        self.save_name.clear();
        self.load_preset(idx);
    }

    fn playlists_view(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("PLAYLISTS — line up sounds for a set and step through them live").strong().color(TEXT_DIM));
        });
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            // playlist list
            egui::Frame::default().fill(BG1).corner_radius(8.0).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                ui.set_width(200.0);
                ui.set_min_height(300.0);
                ui.vertical(|ui| {
                for (i, (name, songs)) in self.playlists.iter().enumerate() {
                    if ui.selectable_label(self.cur_playlist == i, format!("{}  ({})", name, songs.len())).clicked() {
                        self.cur_playlist = i;
                    }
                }
                ui.separator();
                ui.add(egui::TextEdit::singleline(&mut self.new_pl_name).hint_text("New playlist name").desired_width(f32::INFINITY));
                if ui.button("+ New playlist").clicked() {
                    let n = if self.new_pl_name.trim().is_empty() { format!("Playlist {}", self.playlists.len() + 1) } else { self.new_pl_name.trim().to_string() };
                    self.playlists.push((n, Vec::new()));
                    self.cur_playlist = self.playlists.len() - 1;
                    self.new_pl_name.clear();
                }
                if !self.playlists.is_empty() && ui.button("Delete playlist").clicked() {
                    let at = self.cur_playlist.min(self.playlists.len() - 1);
                    let gone = self.playlists.remove(at);
                    self.deleted_playlist = Some((at, gone));
                    self.cur_playlist = 0;
                }
                if let Some((_, (name, _))) = &self.deleted_playlist {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(format!("Deleted “{name}”")).color(TEXT_DIM));
                    if ui.button("Undo delete").clicked() {
                        let (at, pl) = self.deleted_playlist.take().unwrap();
                        let at = at.min(self.playlists.len());
                        self.playlists.insert(at, pl);
                        self.cur_playlist = at;
                    }
                }
                });
            });
            if self.playlists.is_empty() {
                ui.label("Make a playlist to get started.");
                return;
            }
            let pl = self.cur_playlist.min(self.playlists.len() - 1);
            let cur = self.part_preset[self.cur_part];
            ui.vertical(|ui| {
                // stage display
                let pos = self.playlists[pl].1.iter().position(|&i| i == cur);
                egui::Frame::default().fill(Color32::from_rgb(12, 12, 14)).corner_radius(8.0).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let songs = self.playlists[pl].1.clone();
                        let step = |d: i32| -> Option<usize> {
                            if songs.is_empty() { return None; }
                            let p = pos.map(|p| p as i32).unwrap_or(-1);
                            Some(songs[(p + d).rem_euclid(songs.len() as i32) as usize])
                        };
                        if ui.add(egui::Button::new(egui::RichText::new("◀  Previous").size(18.0)).min_size(Vec2::new(180.0, 56.0))).clicked() {
                            if let Some(i) = step(-1) { self.load_preset(i); }
                        }
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(match pos { Some(p) => format!("SONG {} OF {}", p + 1, songs.len()), None => "NOT IN THIS PLAYLIST".into() }).size(11.0).color(ACCENT));
                            ui.label(egui::RichText::new(&self.library[cur].name).size(28.0).strong().color(Color32::WHITE));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(egui::RichText::new("Next  ▶").size(18.0)).min_size(Vec2::new(180.0, 56.0))).clicked() {
                                if let Some(i) = step(1) { self.load_preset(i); }
                            }
                        });
                    });
                });
                ui.add_space(8.0);
                let mut action: Option<(usize, i32)> = None;
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (k, &i) in self.playlists[pl].1.iter().enumerate() {
                        let p = &self.library[i];
                        egui::Frame::default().fill(if i == cur { Color32::from_rgb(70, 48, 30) } else { BG1 }).corner_radius(6.0).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(format!("{:>2}", k + 1)).color(ACCENT).monospace());
                                if ui.add(egui::Button::new(egui::RichText::new(&p.name).strong()).frame(false)).clicked() { action = Some((k, 0)); }
                                ui.label(egui::RichText::new(format!("{} · {}", p.kind, INSTRUMENTS[p.instrument].name)).color(TEXT_DIM));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let b = |t: &str| egui::Button::new(egui::RichText::new(t).size(14.0)).min_size(Vec2::new(28.0, 24.0));
                                    if ui.add(b("🗙")).on_hover_text("Remove from playlist").clicked() { action = Some((k, 9)); }
                                    if ui.add(b("⏷")).on_hover_text("Move down").clicked() { action = Some((k, 1)); }
                                    if ui.add(b("⏶")).on_hover_text("Move up").clicked() { action = Some((k, -1)); }
                                });
                            });
                        });
                    }
                    if self.playlists[pl].1.is_empty() {
                        ui.label(egui::RichText::new("Empty — in Explore, pick a sound and press “Add to playlist”.").color(TEXT_DIM));
                    }
                    if ui.button(format!("+ Add current sound ({})", self.library[cur].name)).clicked() {
                        self.playlists[pl].1.push(cur);
                    }
                });
                if let Some((k, a)) = action {
                    let list = &mut self.playlists[pl].1;
                    match a {
                        0 => { let i = list[k]; self.load_preset(i); }
                        9 => { list.remove(k); }
                        d => { let j = k as i32 + d; if j >= 0 && (j as usize) < list.len() { list.swap(k, j as usize); } }
                    }
                }
            });
        });
    }

    fn studio(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("STUDIO — shape each part's sound").strong().color(TEXT_DIM));
        if self.mode == Mode::Split {
            ui.horizontal(|ui| {
                ui.label("Split point:");
                let mut sp = self.split_point as i32;
                if ui.add(egui::Slider::new(&mut sp, 36..=96).custom_formatter(|v, _| note_name(v as u8))).changed() {
                    self.split_point = sp as u8;
                    self.push_mode();
                }
                ui.label(egui::RichText::new("Part 2 plays below, Part 1 above").color(TEXT_DIM));
            });
        }
        ui.add_space(6.0);
        let parts = if self.mode == Mode::Single { 1 } else { 2 };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.columns(parts, |cols| {
                for (pi, ui) in cols.iter_mut().enumerate() {
                    let sel = self.cur_part == pi;
                    egui::Frame::default()
                        .fill(BG1)
                        .corner_radius(8.0)
                        .stroke(Stroke::new(1.0, if sel { ACCENT } else { BG2 }))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            let idx = self.part_preset[pi];
                            ui.horizontal(|ui| {
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(110.0, 70.0), Sense::click());
                                paint_art(ui.painter(), r, self.library[idx].instrument);
                                if resp.clicked() { self.cur_part = pi; }
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(format!("PART {}", pi + 1)).size(11.0).color(ACCENT));
                                    ui.label(egui::RichText::new(&self.library[idx].name).strong().size(15.0));
                                    ui.label(egui::RichText::new(INSTRUMENTS[self.library[idx].instrument].name).color(TEXT_DIM));
                                    ui.horizontal(|ui| {
                                        if ui.button("Browse…").clicked() { self.cur_part = pi; self.tab = Tab::Explore; }
                                        ui.label("Octave");
                                        let mut t = self.part_transpose[pi] as i32;
                                        if ui.add(egui::DragValue::new(&mut t).range(-3..=3)).changed() {
                                            self.part_transpose[pi] = t as i8;
                                            self.push_part(pi);
                                        }
                                    });
                                });
                            });
                            ui.add_space(6.0);
                            let mut changed = false;
                            let p = &mut self.part_patch[pi];
                            let eng = p.engine;
                            let section = |ui: &mut egui::Ui, t: &str| { ui.label(egui::RichText::new(t).size(11.0).strong().color(TEXT_DIM)); };
                            match eng {
                                EngineKind::Organ => {
                                    section(ui, "DRAWBARS");
                                    ui.horizontal(|ui| {
                                        let names = ["16'", "5⅓'", "8'", "4'", "2⅔'", "2'", "1⅗'", "1⅓'", "1'"];
                                        for (k, n) in names.iter().enumerate() {
                                            ui.vertical(|ui| {
                                                changed |= ui.add(egui::Slider::new(&mut p.drawbars[k], 0.0..=1.0).vertical().show_value(false)).changed();
                                                ui.label(egui::RichText::new(*n).size(10.0));
                                            });
                                        }
                                    });
                                }
                                EngineKind::Vocal => {
                                    section(ui, "VOICE");
                                    ui.horizontal_wrapped(|ui| {
                                        changed |= knob(ui, &mut p.formant, "Vowel", 38.0, KNOB);
                                        let mut d = (p.detune / 40.0).clamp(0.0, 1.0);
                                        if knob(ui, &mut d, "Ensemble", 38.0, KNOB) { p.detune = d * 40.0; changed = true; }
                                        changed |= knob(ui, &mut p.cutoff, "Tone", 38.0, KNOB);
                                        changed |= knob(ui, &mut p.spread, "Width", 38.0, KNOB);
                                    });
                                }
                                EngineKind::Piano | EngineKind::Drums => {
                                    section(ui, if eng == EngineKind::Piano { "PIANO" } else { "DRUM KIT  (C kick · C# rim · D snare · D# clap · E F G toms · F# hat · G# cowbell · A crash · A# open hat · B ride)" });
                                    ui.horizontal_wrapped(|ui| {
                                        changed |= knob(ui, &mut p.cutoff, "Tone", 38.0, KNOB);
                                        changed |= knob(ui, &mut p.reso, "Reso", 38.0, KNOB);
                                        changed |= knob(ui, &mut p.spread, "Width", 38.0, KNOB);
                                    });
                                }
                                EngineKind::Modal | EngineKind::Pluck => {
                                    section(ui, if eng == EngineKind::Modal { "MODAL RESONATOR  (Mutable Instruments Plaits model)" } else { "PLUCKED STRING  (Mutable Instruments Plaits model)" });
                                    ui.horizontal_wrapped(|ui| {
                                        let sname = "Structure";
                                        changed |= knob(ui, &mut p.structure, sname, 38.0, KNOB);
                                        changed |= knob(ui, &mut p.cutoff, "Brightness", 38.0, KNOB);
                                        changed |= knob(ui, &mut p.damping, "Ring", 38.0, KNOB);
                                        changed |= knob(ui, &mut p.spread, "Width", 38.0, KNOB);
                                    });
                                }
                                EngineKind::Fm | EngineKind::EPiano => {
                                    section(ui, if eng == EngineKind::Fm { "FM OPERATORS  (six-operator, DX7-style)" } else { "FM OPERATORS" });
                                    if eng == EngineKind::Fm {
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new("Voicing").size(11.0).color(TEXT_DIM));
                                            for (k, n) in ["Standard", "E-Piano", "Bells"].iter().enumerate() {
                                                if ui.selectable_label(p.fm_voicing as usize == k, *n).clicked() && p.fm_voicing as usize != k {
                                                    p.fm_voicing = k as u8;
                                                    changed = true;
                                                }
                                            }
                                        });
                                    }
                                    ui.horizontal_wrapped(|ui| {
                                        let mut r = (p.fm_ratio / 8.0).clamp(0.0, 1.0);
                                        if knob(ui, &mut r, "Ratio", 38.0, KNOB) { p.fm_ratio = (r * 16.0).round() / 2.0; p.fm_ratio = p.fm_ratio.max(0.5); changed = true; }
                                        let mut ix = (p.fm_index / 8.0).clamp(0.0, 1.0);
                                        if knob(ui, &mut ix, "Index", 38.0, KNOB) { p.fm_index = ix * 8.0; changed = true; }
                                        let mut fd = (p.fm_decay / 4.0).clamp(0.0, 1.0);
                                        if knob(ui, &mut fd, "Mod Decay", 38.0, KNOB) { p.fm_decay = fd * 4.0; changed = true; }
                                    });
                                }
                                _ => {
                                    section(ui, "OSCILLATORS");
                                    ui.horizontal_wrapped(|ui| {
                                        changed |= knob(ui, &mut p.saw, "Saw", 38.0, KNOB);
                                        changed |= knob(ui, &mut p.square, "Square", 38.0, KNOB);
                                        changed |= knob(ui, &mut p.sub, "Sub", 38.0, KNOB);
                                        changed |= knob(ui, &mut p.noise, "Noise", 38.0, KNOB);
                                        let mut d = (p.detune / 40.0).clamp(0.0, 1.0);
                                        if knob(ui, &mut d, "Detune", 38.0, KNOB) { p.detune = d * 40.0; changed = true; }
                                        let mut g = (p.glide / 0.5).clamp(0.0, 1.0);
                                        if knob(ui, &mut g, "Glide", 38.0, KNOB) { p.glide = g * 0.5; changed = true; }
                                        let mut u = (p.unison as f32 - 1.0) / 3.0;
                                        if knob(ui, &mut u, "Unison", 38.0, KNOB) { p.unison = 1 + (u * 3.0).round() as u8; changed = true; }
                                        changed |= knob(ui, &mut p.spread, "Width", 38.0, KNOB);
                                    });
                                    ui.horizontal(|ui| {
                                        changed |= ui.checkbox(&mut p.mono, "Mono / legato").changed();
                                        changed |= ui.checkbox(&mut p.poles4, "Steep filter (24 dB)").changed();
                                    });
                                    section(ui, "FILTER");
                                    ui.horizontal_wrapped(|ui| {
                                        let c = KNOB;
                                        changed |= knob(ui, &mut p.cutoff, "Cutoff", 38.0, c);
                                        changed |= knob(ui, &mut p.reso, "Reso", 38.0, c);
                                        changed |= knob(ui, &mut p.env_amt, "Env Amt", 38.0, c);
                                        changed |= knob(ui, &mut p.keytrack, "Key Trk", 38.0, c);
                                        changed |= knob(ui, &mut p.drive, "Drive", 38.0, c);
                                        let mut fa = (p.f_attack / 4.0).sqrt().clamp(0.0, 1.0);
                                        if knob(ui, &mut fa, "F.Atk", 38.0, c) { p.f_attack = fa * fa * 4.0; changed = true; }
                                        let mut fd = (p.f_decay / 4.0).sqrt().clamp(0.0, 1.0);
                                        if knob(ui, &mut fd, "F.Dec", 38.0, c) { p.f_decay = fd * fd * 4.0; changed = true; }
                                        changed |= knob(ui, &mut p.f_sustain, "F.Sus", 38.0, c);
                                    });
                                }
                            }
                            section(ui, "AMP ENVELOPE");
                            ui.horizontal_wrapped(|ui| {
                                let c = KNOB;
                                let mut a = (p.attack / 5.0).sqrt().clamp(0.0, 1.0);
                                if knob(ui, &mut a, "Attack", 38.0, c) { p.attack = a * a * 5.0; changed = true; }
                                let mut d = (p.decay / 5.0).sqrt().clamp(0.0, 1.0);
                                if knob(ui, &mut d, "Decay", 38.0, c) { p.decay = d * d * 5.0; changed = true; }
                                changed |= knob(ui, &mut p.sustain, "Sustain", 38.0, c);
                                let mut r = (p.release / 6.0).sqrt().clamp(0.0, 1.0);
                                if knob(ui, &mut r, "Release", 38.0, c) { p.release = r * r * 6.0; changed = true; }
                            });
                            section(ui, "ARPEGGIATOR");
                            ui.horizontal_wrapped(|ui| {
                                for (m, n) in [(0u8, "Off"), (1, "Up"), (2, "Up/Down"), (3, "Random")] {
                                    if chip(ui, p.arp == m, n) { p.arp = m; changed = true; }
                                }
                                let c = KNOB;
                                let mut rt = ((p.arp_rate - 2.0) / 14.0).clamp(0.0, 1.0);
                                if knob(ui, &mut rt, "Rate", 34.0, c) { p.arp_rate = 2.0 + rt * 14.0; changed = true; }
                                let mut oc = (p.arp_oct as f32 - 1.0) / 2.0;
                                if knob(ui, &mut oc, "Octaves", 34.0, c) { p.arp_oct = 1 + (oc * 2.0).round() as u8; changed = true; }
                                changed |= knob(ui, &mut p.arp_gate, "Gate", 34.0, c);
                            });
                            section(ui, "LFO & EFFECTS");
                            ui.horizontal_wrapped(|ui| {
                                let c = KNOB;
                                let mut lr = (p.lfo_rate / 10.0).clamp(0.0, 1.0);
                                if knob(ui, &mut lr, "LFO Rate", 38.0, c) { p.lfo_rate = lr * 10.0; changed = true; }
                                let mut lp = (p.lfo_pitch / 1.0).clamp(0.0, 1.0);
                                if knob(ui, &mut lp, "Vibrato", 38.0, c) { p.lfo_pitch = lp; changed = true; }
                                changed |= knob(ui, &mut p.lfo_cutoff, "Wah", 38.0, c);
                                changed |= knob(ui, &mut p.lfo_amp, "Tremolo", 38.0, c);
                                changed |= knob(ui, &mut p.chorus, "Chorus", 38.0, c);
                                changed |= knob(ui, &mut p.delay, "Delay", 38.0, c);
                                let mut dt = (p.delay_time / 1.0).clamp(0.0, 1.0);
                                if knob(ui, &mut dt, "Dly Time", 38.0, c) { p.delay_time = dt.max(0.02); changed = true; }
                                changed |= knob(ui, &mut p.reverb, "Reverb", 38.0, c);
                            });
                            if changed {
                                self.push_part(pi);
                            }
                        });
                }
            });
        });
    }

    fn bottom(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("keys")
            .exact_height(262.0)
            .frame(egui::Frame::default().fill(BG0).inner_margin(egui::Margin::symmetric(12, 8)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let part = self.cur_part;
                    // macros
                    egui::Frame::default().fill(BG1).corner_radius(8.0).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(format!("MACROS · PART {}", part + 1)).size(10.0).strong().color(TEXT_DIM));
                            ui.horizontal(|ui| {
                                let mut changed = false;
                                for (k, name) in MACRO_NAMES.iter().enumerate() {
                                    changed |= knob(ui, &mut self.macros[part][k], name, 50.0, ACCENT);
                                }
                                if changed {
                                    let m = self.macros[part];
                                    self.synth.lock().unwrap().set_macros(part, m);
                                }
                            });
                        });
                    });
                    // quick controls (Studio already shows these knobs)
                    if self.tab != Tab::Studio { egui::Frame::default().fill(BG1).corner_radius(8.0).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("CONTROLS").size(10.0).strong().color(TEXT_DIM));
                            ui.horizontal(|ui| {
                                let p = &mut self.part_patch[part];
                                let c = KNOB;
                                let mut changed = false;
                                changed |= knob(ui, &mut p.cutoff, "Cutoff", 34.0, c);
                                changed |= knob(ui, &mut p.reso, "Reso", 34.0, c);
                                let mut a = (p.attack / 5.0).sqrt().clamp(0.0, 1.0);
                                if knob(ui, &mut a, "Attack", 34.0, c) { p.attack = a * a * 5.0; changed = true; }
                                let mut r = (p.release / 6.0).sqrt().clamp(0.0, 1.0);
                                if knob(ui, &mut r, "Release", 34.0, c) { p.release = r * r * 6.0; changed = true; }
                                changed |= knob(ui, &mut p.chorus, "Chorus", 34.0, c);
                                changed |= knob(ui, &mut p.delay, "Delay", 34.0, c);
                                changed |= knob(ui, &mut p.reverb, "Reverb", 34.0, c);
                                let mut v = self.part_vol[part];
                                if knob(ui, &mut v, "Volume", 34.0, ACCENT) { self.part_vol[part] = v; changed = true; }
                                if changed { self.push_part(part); }
                            });
                        });
                    }); }
                    // scope
                    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 86.0), Sense::hover());
                    ui.painter().rect_filled(r, 8.0, Color32::from_rgb(10, 14, 12));
                    // find a rising zero crossing for a stable picture
                    let n = self.scope.len();
                    let mut start = 0;
                    for i in 1..n / 2 {
                        if self.scope[i - 1] < 0.0 && self.scope[i] >= 0.0 { start = i; break; }
                    }
                    let span = 400.min(n - start);
                    let pts: Vec<Pos2> = (0..span)
                        .map(|i| Pos2::new(r.left() + 6.0 + i as f32 / span as f32 * (r.width() - 12.0), r.center().y - self.scope[start + i].clamp(-1.0, 1.0) * r.height() * 0.42))
                        .collect();
                    ui.painter().line_segment([Pos2::new(r.left() + 4.0, r.center().y), Pos2::new(r.right() - 4.0, r.center().y)], Stroke::new(1.0, Color32::from_rgb(30, 50, 40)));
                    ui.painter().add(egui::Shape::line(pts, Stroke::new(1.6, Color32::from_rgb(110, 255, 160))));
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    // wheels
                    let wh = 120.0;
                    for (wi, name) in ["Pitch", "Mod"].iter().enumerate() {
                        ui.vertical(|ui| {
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(26.0, wh), Sense::drag());
                            ui.painter().rect_filled(r, 5.0, Color32::from_rgb(12, 12, 14));
                            let val = if wi == 0 { &mut self.bend } else { &mut self.modwheel };
                            if resp.dragged() {
                                if let Some(p) = resp.interact_pointer_pos() {
                                    let t = 1.0 - ((p.y - r.top()) / r.height()).clamp(0.0, 1.0);
                                    *val = if wi == 0 { t * 2.0 - 1.0 } else { t };
                                }
                            } else if wi == 0 {
                                *val = 0.0;
                            }
                            let t = if wi == 0 { (*val + 1.0) / 2.0 } else { *val };
                            let y = r.bottom() - t * r.height();
                            ui.painter().rect_filled(Rect::from_center_size(Pos2::new(r.center().x, y.clamp(r.top() + 6.0, r.bottom() - 6.0)), Vec2::new(22.0, 12.0)), 3.0, if wi == 0 { Color32::from_gray(160) } else { ACCENT });
                            ui.label(egui::RichText::new(*name).size(10.0).color(TEXT_DIM));
                        });
                    }
                    {
                        let mut s = self.synth.lock().unwrap();
                        s.bend = self.bend;
                        s.modwheel = self.modwheel;
                    }
                    ui.vertical(|ui| {
                        if ui.small_button("Oct +").clicked() { self.octave = (self.octave + 1).min(3); }
                        ui.label(egui::RichText::new(format!("{:+}", self.octave)).color(ACCENT));
                        if ui.small_button("Oct −").clicked() { self.octave = (self.octave - 1).max(-3); }
                        if ui.small_button("Panic").clicked() {
                            self.synth.lock().unwrap().all_notes_off();
                            self.held.clear();
                        }
                    });
                    self.keyboard(ui, wh + 14.0);
                });
            });
    }

    fn keyboard(&mut self, ui: &mut egui::Ui, h: f32) {
        let lo: u8 = 36;
        let hi: u8 = 96;
        let whites: Vec<u8> = (lo..=hi).filter(|n| ![1, 3, 6, 8, 10].contains(&(n % 12))).collect();
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
        let kw = w / whites.len() as f32;
        let mut white_rect = std::collections::HashMap::new();
        for (i, &n) in whites.iter().enumerate() {
            white_rect.insert(n, Rect::from_min_size(Pos2::new(rect.left() + i as f32 * kw, rect.top()), Vec2::new(kw, h)));
        }
        let black_rect = |n: u8| -> Option<Rect> {
            if ![1, 3, 6, 8, 10].contains(&(n % 12)) { return None; }
            let left = white_rect.get(&(n - 1))?;
            Some(Rect::from_min_size(Pos2::new(left.right() - kw * 0.32, rect.top()), Vec2::new(kw * 0.64, h * 0.62)))
        };
        let hit = |p: Pos2| -> Option<(u8, f32)> {
            for n in lo..=hi {
                if let Some(r) = black_rect(n) { if r.contains(p) { return Some((n, ((p.y - r.top()) / r.height()).clamp(0.2, 1.0))); } }
            }
            for (&n, r) in white_rect.iter() {
                if r.contains(p) { return Some((n, ((p.y - r.top()) / r.height()).clamp(0.2, 1.0))); }
            }
            None
        };
        // mouse play
        let target = if resp.is_pointer_button_down_on() { resp.interact_pointer_pos().and_then(hit) } else { None };
        let cur = self.mouse_note;
        match (cur, target) {
            (Some(c), Some((t, v))) if c != t => { self.note_off(c); self.note_on(t, v); self.mouse_note = Some(t); }
            (None, Some((t, v))) => { self.note_on(t, v); self.mouse_note = Some(t); }
            (Some(c), None) => { self.note_off(c); self.mouse_note = None; }
            _ => {}
        }
        let painter = ui.painter();
        let split = if self.mode == Mode::Split { Some(self.split_point) } else { None };
        for &n in whites.iter() {
            let r = white_rect[&n];
            let on = self.held.contains(&n);
            let base = if split.map(|s| n < s).unwrap_or(false) { Color32::from_rgb(222, 232, 245) } else { Color32::from_gray(240) };
            painter.rect_filled(r.shrink2(Vec2::new(0.5, 0.0)), 3.0, if on { ACCENT } else { base });
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_gray(90)), StrokeKind::Inside);
            if n % 12 == 0 {
                painter.text(Pos2::new(r.center().x, r.bottom() - 10.0), egui::Align2::CENTER_CENTER, note_name(n), egui::FontId::proportional(9.0), Color32::from_gray(110));
            }
        }
        for n in lo..=hi {
            if let Some(r) = black_rect(n) {
                let on = self.held.contains(&n);
                painter.rect_filled(r, 2.0, if on { ACCENT } else { Color32::from_gray(22) });
                painter.rect_filled(Rect::from_min_max(Pos2::new(r.left() + 2.0, r.bottom() - 6.0), Pos2::new(r.right() - 2.0, r.bottom() - 2.0)), 1.0, Color32::from_gray(60));
            }
        }
        if let Some(sp) = split {
            if let Some(r) = white_rect.get(&sp) {
                painter.line_segment([Pos2::new(r.left(), rect.top()), Pos2::new(r.left(), rect.bottom())], Stroke::new(3.0, ACCENT));
            }
        }
        // computer keyboard range marker
        let base = (60 + self.octave * 12).clamp(lo as i32, hi as i32) as u8;
        if let Some(r) = white_rect.get(&base) {
            painter.rect_filled(Rect::from_min_size(Pos2::new(r.left(), rect.top() - 4.0), Vec2::new(kw * 9.0, 3.0)), 1.0, Color32::from_rgb(90, 180, 255));
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame += 1;
        self.handle_computer_keys(ctx);
        {
            let mut s = self.synth.lock().unwrap();
            if self._stream.is_none() {
                // no audio device: still run the engine so the scope moves
                let mut buf = std::mem::take(&mut self.scratch);
                s.render(&mut buf, 2);
                self.scratch = buf;
            }
            let n = s.scope.len();
            let pos = s.scope_pos;
            for i in 0..n {
                self.scope[i] = s.scope[(pos + i) % n];
            }
            self.level = s.level;
            self.voices = s.active_voices();
        }
        self.top_bar(ctx);
        self.bottom(ctx);
        match self.tab {
            Tab::Explore => {
                self.filters_panel(ctx);
                self.info_panel(ctx);
                egui::CentralPanel::default().frame(egui::Frame::default().fill(BG1).inner_margin(egui::Margin::same(10))).show(ctx, |ui| self.preset_list(ui));
            }
            Tab::Playlists => {
                egui::CentralPanel::default().frame(egui::Frame::default().fill(BG0).inner_margin(egui::Margin::same(12))).show(ctx, |ui| self.playlists_view(ui));
            }
            Tab::Studio => {
                egui::CentralPanel::default().frame(egui::Frame::default().fill(BG0).inner_margin(egui::Margin::same(12))).show(ctx, |ui| self.studio(ui));
            }
        }
        // screenshot handling
        if let Some(path) = self.screenshot.clone() {
            if self.frame >= 120 && !self.shot_requested {
                self.shot_requested = true;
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
        ctx.request_repaint();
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
            let mut v = egui::Visuals::dark();
            v.panel_fill = BG1;
            v.window_fill = BG1;
            v.extreme_bg_color = Color32::from_rgb(14, 14, 16);
            v.selection.bg_fill = Color32::from_rgb(120, 70, 30);
            v.selection.stroke = Stroke::new(1.0, ACCENT);
            v.widgets.inactive.weak_bg_fill = BG2;
            cc.egui_ctx.set_visuals(v);
            Ok(Box::new(App::new(screenshot)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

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
