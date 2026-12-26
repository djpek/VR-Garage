//! The window, in the Night Stint colours.

use crate::control::{Cmd, Control, State};
use crate::probe::Preset;
use crate::settings::{Settings, Streamer};
use egui::{pos2, vec2, Align, Color32, CornerRadius, FontFamily, FontId, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const BG: Color32 = Color32::from_rgb(0x05, 0x0c, 0x1a);
const BG2: Color32 = Color32::from_rgb(0x0d, 0x2a, 0x52);
const CARD: Color32 = Color32::from_rgb(0x0f, 0x1c, 0x30);
const TEXT: Color32 = Color32::from_rgb(0xe6, 0xf0, 0xff);
const ACCENT: Color32 = Color32::from_rgb(0x3f, 0xd0, 0xff);
const ACCENT_D: Color32 = Color32::from_rgb(0x03, 0x20, 0x2c);
const GOOD: Color32 = Color32::from_rgb(0x5e, 0xe3, 0x9a);
const WARN: Color32 = Color32::from_rgb(0xff, 0xd2, 0x4a);
const BAD: Color32 = Color32::from_rgb(0xff, 0x7b, 0x7b);
const VIOLET: Color32 = Color32::from_rgb(0xa9, 0x8f, 0xff);

fn mix(base: Color32, c: Color32, a: u8) -> Color32 {
    let t = a as f32 / 255.0;
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(base.r(), c.r()), f(base.g(), c.g()), f(base.b(), c.b()))
}
fn muted() -> Color32 {
    mix(CARD, Color32::from_rgb(0xb4, 0xc8, 0xe8), 0xb8)
}
fn faint() -> Color32 {
    mix(CARD, Color32::from_rgb(0xb4, 0xc8, 0xe8), 0x80)
}
fn white(a: u8) -> Color32 {
    mix(CARD, Color32::from_rgb(0xa8, 0xcc, 0xff), a)
}
fn tint(c: Color32, a: u8) -> Color32 {
    mix(CARD, c, a)
}
fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
fn semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semi".into()))
}

fn fonts(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    for (name, bytes) in [("sn-regular", &include_bytes!("../assets/SNPro-Regular.ttf")[..]), ("sn-semi", &include_bytes!("../assets/SNPro-SemiBold.ttf")[..]), ("sn-bold", &include_bytes!("../assets/SNPro-Bold.ttf")[..])] {
        f.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(bytes)));
    }
    let fallback = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (fam, first) in [(FontFamily::Proportional, "sn-regular"), (FontFamily::Name("semi".into()), "sn-semi"), (FontFamily::Name("bold".into()), "sn-bold")] {
        let mut v = vec![first.to_string()];
        v.extend(fallback.iter().cloned());
        f.families.insert(fam, v);
    }
    ctx.set_fonts(f);
}

fn style(ctx: &egui::Context) {
    let mut st = (*ctx.style()).clone();
    st.visuals = egui::Visuals::dark();
    st.visuals.override_text_color = Some(TEXT);
    st.visuals.panel_fill = BG;
    st.visuals.window_fill = Color32::from_rgb(0x0c, 0x18, 0x2b);
    st.visuals.selection.bg_fill = tint(ACCENT, 0x70);
    st.visuals.extreme_bg_color = mix(CARD, Color32::BLACK, 0x40);
    st.visuals.widgets.inactive.bg_fill = white(0x26);
    st.visuals.widgets.inactive.weak_bg_fill = white(0x14);
    st.visuals.widgets.hovered.bg_fill = white(0x3a);
    st.visuals.widgets.hovered.weak_bg_fill = white(0x26);
    st.visuals.widgets.active.weak_bg_fill = white(0x30);
    for w in [&mut st.visuals.widgets.inactive, &mut st.visuals.widgets.hovered, &mut st.visuals.widgets.active, &mut st.visuals.widgets.noninteractive, &mut st.visuals.widgets.open] {
        w.corner_radius = CornerRadius::same(10);
        w.bg_stroke = Stroke::new(1.0_f32, white(0x1c));
        w.fg_stroke = Stroke::new(1.0_f32, TEXT);
    }
    st.spacing.item_spacing = vec2(8.0, 8.0);
    st.spacing.interact_size.y = 26.0;
    st.spacing.scroll.floating = true;
    st.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.5));
    st.text_styles.insert(egui::TextStyle::Button, semi(14.5));
    st.text_styles.insert(egui::TextStyle::Small, FontId::proportional(12.5));
    ctx.set_style(st);
}

fn card(ui: &mut Ui, title: &str, trailing: impl FnOnce(&mut Ui), body: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, white(0x2b)))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(18))
        .shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_rgba_unmultiplied(0, 0, 0, 0x50) })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(4.0, 18.0), Sense::hover());
                ui.painter().rect_filled(r, 2.0, ACCENT);
                ui.label(RichText::new(title).font(semi(17.0)));
                ui.with_layout(Layout::right_to_left(Align::Center), trailing);
            });
            ui.add_space(4.0);
            body(ui);
        });
    ui.add_space(6.0);
}
fn caption(ui: &mut Ui, s: &str) {
    ui.add(egui::Label::new(RichText::new(s).size(12.5).color(muted())).wrap());
}
fn section(ui: &mut Ui, s: &str) {
    ui.add_space(2.0);
    ui.label(RichText::new(s.to_uppercase()).font(semi(11.5)).color(faint()).extra_letter_spacing(0.6));
}
fn pill(ui: &mut Ui, s: &str, c: Color32) {
    egui::Frame::new().fill(tint(c, 0x30)).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(10, 4)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (r, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 3.5, c);
            ui.label(RichText::new(s).size(12.5).color(c));
        });
    });
}

#[derive(Clone, Copy, PartialEq)]
#[allow(dead_code)]
enum Btn {
    Primary,
    Soft,
    Danger,
    Stop,
}
fn button(ui: &mut Ui, label: &str, kind: Btn, full: bool) -> egui::Response {
    let (bg, fg) = match kind {
        Btn::Primary => (ACCENT, ACCENT_D),
        Btn::Soft => (white(0x1c), TEXT),
        Btn::Danger => (tint(BAD, 0x38), BAD),
        Btn::Stop => (Color32::from_rgb(0xe5, 0x48, 0x4d), Color32::WHITE),
    };
    let galley = ui.painter().layout_no_wrap(label.to_string(), semi(14.5), fg);
    let w = if full { ui.available_width() } else { galley.size().x + 32.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 38.0), Sense::click());
    let t = ui.ctx().animate_bool(resp.id, resp.hovered());
    let fill = mix(bg, Color32::WHITE, (t * if matches!(kind, Btn::Primary | Btn::Stop) { 50.0 } else { 26.0 }) as u8);
    let rect = if resp.is_pointer_button_down_on() { rect.shrink(1.0) } else { rect };
    ui.painter().rect_filled(rect, 19.0, fill);
    if kind == Btn::Soft {
        ui.painter().rect_stroke(rect, 19.0, Stroke::new(1.0_f32, white(0x1c)), StrokeKind::Inside);
    }
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn switch_row(ui: &mut Ui, label: &str, help: &str, on: &mut bool) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(semi(14.5)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (rect, resp) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::click());
            let t = ui.ctx().animate_bool(resp.id, *on);
            ui.painter().rect_filled(rect, 12.0, mix(white(0x26), ACCENT, (t * 255.0) as u8));
            let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t);
            ui.painter().circle_filled(pos2(x, rect.center().y), 9.0, Color32::WHITE);
            clicked = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
        });
    });
    if !help.is_empty() {
        caption(ui, help);
    }
    if clicked {
        *on = !*on;
    }
    clicked
}

#[allow(dead_code)]
/// A slider row. Double-click the name to put it back to `reset`.
fn slider(ui: &mut Ui, name: &str, help: &str, v: &mut f32, lo: f32, hi: f32, reset: f32, show: impl Fn(f32) -> String) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let r = ui.add(egui::Label::new(RichText::new(name).font(semi(14.5))).sense(Sense::click())).on_hover_text(format!("{help}\nDouble-click to reset."));
        if r.double_clicked() {
            *v = reset;
            changed = true;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(show(*v)).font(semi(14.0)).color(ACCENT)));
    });
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::click_and_drag());
    let track = Rect::from_min_max(pos2(rect.left() + 9.0, rect.center().y - 2.0), pos2(rect.right() - 9.0, rect.center().y + 2.0));
    if let (true, Some(p)) = (resp.dragged() || resp.clicked(), resp.interact_pointer_pos()) {
        let t = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
        let steps = 200.0;
        let nv = lo + (t * steps).round() / steps * (hi - lo);
        changed |= nv != *v;
        *v = nv;
    }
    let t = ((*v - lo) / (hi - lo)).clamp(0.0, 1.0);
    let x = track.left() + t * track.width();
    ui.painter().rect_filled(track, 2.0, white(0x26));
    ui.painter().rect_filled(Rect::from_min_max(track.min, pos2(x, track.bottom())), 2.0, ACCENT);
    ui.painter().circle_filled(pos2(x, rect.center().y), 8.0, ACCENT);
    ui.painter().circle_filled(pos2(x, rect.center().y), 3.0, Color32::WHITE);
    changed
}
#[allow(dead_code)]
fn stat(ui: &mut Ui, label: &str, value: &str, c: Color32) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.label(RichText::new(label.to_uppercase()).font(semi(10.5)).color(faint()).extra_letter_spacing(0.5));
        ui.label(RichText::new(value).font(bold(19.0)).color(c));
    });
}
fn entry(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> egui::Response {
    egui::Frame::new()
        .fill(white(0x14))
        .stroke(Stroke::new(1.0_f32, white(0x1c)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| ui.add(egui::TextEdit::singleline(text).hint_text(RichText::new(hint).color(faint())).frame(false).desired_width(width)))
        .inner
}


pub struct App {
    ctl: Arc<Control>,
    s: Settings,
    dirty: bool,
    last_save: Instant,
    applied_top: Option<bool>,
    new_app: (String, String),
}

/// A row with a coloured dot: good, warning, bad or off.
fn status_row(ui: &mut Ui, label: &str, value: &str, c: Color32, trailing: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(9.0, 9.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 4.5, c);
        ui.label(RichText::new(label).font(semi(14.5)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            trailing(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(value).size(13.5).color(muted())).truncate());
            });
        });
    });
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, ctl: Arc<Control>, s: Settings) -> Self {
        fonts(&cc.egui_ctx);
        style(&cc.egui_ctx);
        App { ctl, s, dirty: false, last_save: Instant::now(), applied_top: None, new_app: (String::new(), String::new()) }
    }
    fn push(&mut self) {
        self.ctl.send(Cmd::Settings(self.s.clone()));
        self.dirty = true;
    }
    fn wivrn(&self) -> bool {
        self.s.streamer == Streamer::Wivrn
    }

    fn header(&mut self, ui: &mut Ui, st: &State) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
            ui.painter().rect_filled(r, 12.0, ACCENT);
            // a headset
            let c = r.center();
            let body = Rect::from_center_size(c, vec2(28.0, 15.0));
            ui.painter().rect_filled(body, 5.0, ACCENT_D);
            ui.painter().rect_filled(Rect::from_center_size(c + vec2(0.0, 8.0), vec2(9.0, 5.0)), 2.0, ACCENT_D);
            ui.painter().circle_filled(c + vec2(-6.5, 0.0), 2.6, ACCENT);
            ui.painter().circle_filled(c + vec2(6.5, 0.0), 2.6, ACCENT);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("VR Garage").font(bold(22.0)));
                ui.label(RichText::new("Headset, streamer, SteamVR and the game, over the cable").size(13.0).color(muted()));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if st.demo {
                    pill(ui, "Demo", VIOLET);
                }
                if !st.busy.is_empty() {
                    pill(ui, &st.busy, WARN);
                } else if st.lmu_running {
                    pill(ui, "Racing", GOOD);
                } else if (self.wivrn() && st.wivrn_running) || (!self.wivrn() && st.alvr_running && st.steamvr_running) {
                    pill(ui, "Ready to race", GOOD);
                } else if st.headset.authorized {
                    pill(ui, "Headset on USB", ACCENT);
                } else {
                    pill(ui, "Plug the headset in", faint());
                }
            });
        });
        ui.add_space(8.0);
    }

    fn go_card(&mut self, ui: &mut Ui, st: &State) {
        let wivrn = self.wivrn();
        let mut act: Vec<Cmd> = vec![];
        let busy = !st.busy.is_empty();
        card(ui, "Race night", |_| {}, |ui| {
            caption(ui, if wivrn { "Sets up the cable, starts WiVRn, waits for it, then launches Le Mans Ultimate." } else { "Sets up the cable, starts ALVR (which brings up SteamVR), waits for both, then launches Le Mans Ultimate." });
            ui.add_space(4.0);
            if busy {
                ui.label(RichText::new(&st.busy).font(semi(14.5)).color(WARN));
            } else if button(ui, "Start race night", Btn::Primary, true).clicked() {
                act.push(Cmd::RaceNight);
            }
            ui.add_space(6.0);
            section(ui, "Step by step");
            // 1. headset
            let h = &st.headset;
            let (c, v) = if !h.adb {
                (BAD, "adb missing".to_string())
            } else if !h.plugged {
                (faint(), "nothing on USB".to_string())
            } else if !h.authorized {
                (WARN, h.note.clone())
            } else {
                (GOOD, format!("{}{}", if h.model.is_empty() { "connected".to_string() } else { h.model.clone() }, h.battery.map(|b| format!(" · battery {b}%")).unwrap_or_default()))
            };
            status_row(ui, "Headset", &v, c, |_| {});
            if h.authorized {
                let app = if wivrn { h.wivrn_app } else { h.alvr_app };
                if app == Some(false) {
                    ui.label(RichText::new(format!("The {} app isn't installed on the headset. Install it from the streamer's own instructions (SideQuest or adb install).", if wivrn { "WiVRn" } else { "ALVR" })).size(12.5).color(WARN));
                }
            }
            // 2. link
            status_row(ui, "USB link", if st.link_ok { "ports forwarded to the headset" } else if h.authorized { "not set up" } else { "needs the headset" }, if st.link_ok { GOOD } else if h.authorized { WARN } else { faint() }, |ui| {
                if h.authorized && !busy && button(ui, if st.link_ok { "Re-link" } else { "Set up link" }, Btn::Soft, false).clicked() {
                    act.push(Cmd::UsbLink);
                }
            });
            // 3. streamer
            let (inst, running, name) = if wivrn { (&st.wivrn, st.wivrn_running, "WiVRn") } else { (&st.alvr, st.alvr_running, "ALVR") };
            status_row(ui, name, if running { "running" } else if inst.found { &inst.note } else { "not found" }, if running { GOOD } else if inst.found { WARN } else { BAD }, |ui| {
                if busy {
                    return;
                }
                if running {
                    if button(ui, "Stop", Btn::Soft, false).clicked() {
                        act.push(Cmd::StopStreamer);
                    }
                } else if button(ui, "Start", Btn::Soft, false).clicked() {
                    act.push(Cmd::StartStreamer);
                }
            });
            let other = if wivrn { st.alvr_running } else { st.wivrn_running };
            if other {
                ui.label(RichText::new(format!("{} is running too. Starting {name} stops it first; the two can't share the headset.", if wivrn { "ALVR" } else { "WiVRn" })).size(12.5).color(WARN));
            }
            // 4. steamvr
            if !wivrn {
                status_row(ui, "SteamVR", if st.steamvr_running { "running" } else if st.steamvr_installed { "installed" } else { "not installed" }, if st.steamvr_running { GOOD } else if st.steamvr_installed { WARN } else { BAD }, |ui| {
                    if busy {
                        return;
                    }
                    if st.steamvr_running {
                        if button(ui, "Stop", Btn::Soft, false).clicked() {
                            act.push(Cmd::StopSteamVr);
                        }
                    } else if button(ui, "Start SteamVR", Btn::Soft, false).clicked() {
                        act.push(Cmd::StartSteamVr);
                    }
                });
                let bad_runtime = st.openvr.contains("xrizer") || st.openvr.contains("OpenComposite");
                status_row(ui, "Steam games will use", &st.openvr, if bad_runtime { WARN } else { GOOD }, |_| {});
                if bad_runtime {
                    ui.label(RichText::new("That's WiVRn's runtime. Games will not go through SteamVR and ALVR until WiVRn is stopped (it puts SteamVR back when it exits).").size(12.5).color(WARN));
                }
            } else {
                status_row(ui, "Steam games will use", &st.openvr, if st.openvr.contains("SteamVR") && st.wivrn_running { WARN } else { GOOD }, |_| {});
            }
            // 5. game
            status_row(ui, "Le Mans Ultimate", if st.lmu_running { "running" } else { "not running" }, if st.lmu_running { GOOD } else { faint() }, |ui| {
                if !busy && !st.lmu_running && button(ui, "Launch", Btn::Soft, false).clicked() {
                    act.push(Cmd::Launch("Le Mans Ultimate".into(), self.s.lmu_cmd.clone()));
                }
            });
            if !self.s.extra_apps.is_empty() {
                section(ui, "Other games");
                caption(ui, "Each starts its own streamer first if it isn't up.");
                ui.horizontal_wrapped(|ui| {
                    for (name, cmd, st_) in &self.s.extra_apps {
                        if busy {
                            continue;
                        }
                        if button(ui, name, Btn::Soft, false).on_hover_text(format!("via {}", if *st_ == Streamer::Wivrn { "WiVRn" } else { "ALVR + SteamVR" })).clicked() {
                            act.push(Cmd::LaunchWith(name.clone(), cmd.clone(), *st_));
                        }
                    }
                });
            }
        });
        for a in act {
            self.ctl.send(a);
        }
    }

    fn headset_card(&mut self, ui: &mut Ui, st: &State) {
        let wivrn = self.wivrn();
        let mut act: Vec<Cmd> = vec![];
        let h = &st.headset;
        let he = &st.health;
        card(ui, "Headset and cable", |ui| {
            if let Some(b) = h.battery {
                pill(ui, &format!("battery {b}%"), if b < 20 { BAD } else if b < 40 { WARN } else { GOOD });
            }
        }, |ui| {
            if !h.authorized {
                caption(ui, "Plug the headset in and allow USB debugging to see more here.");
            } else {
                ui.horizontal_wrapped(|ui| {
                    if button(ui, "Open the streamer app on it", Btn::Soft, false).clicked() {
                        act.push(Cmd::HeadsetOpenApp);
                    }
                    if button(ui, "Wake", Btn::Soft, false).clicked() {
                        act.push(Cmd::HeadsetWake);
                    }
                    if button(ui, "Reboot headset", Btn::Danger, false).on_hover_text("The usual fix when the app in the headset shows a black screen or won't connect.").clicked() {
                        act.push(Cmd::HeadsetReboot);
                    }
                });
            }
            section(ui, "Cable");
            let speed = he.usb_speed.trim();
            let (c, txt) = match speed {
                "" => (faint(), "not seen".to_string()),
                "480" => (BAD, "USB 2 (480 Mbit): that caps the picture and drops frames. Try another port, a blue one, or a different cable.".to_string()),
                "5000" | "10000" | "20000" => (GOOD, format!("USB 3 ({} Mbit)", speed)),
                other => (WARN, format!("{other} Mbit")),
            };
            status_row(ui, "Link speed", &txt, c, |_| {});
            if let Some(auto) = he.usb_autosuspend {
                status_row(ui, "USB power saving", if auto { "on: the port may put the headset to sleep and drop the link" } else { "off (good)" }, if auto { WARN } else { GOOD }, |_| {});
                if auto {
                    caption(ui, r#"To turn it off for good, add to /etc/udev/rules.d/90-quest.rules:  ACTION=="add", ATTR{idVendor}=="2833", ATTR{power/control}="on"   then unplug and replug."#);
                }
            }
            section(ui, "PC");
            let gov = he.governor.as_str();
            status_row(ui, "CPU governor", if gov.is_empty() { "unknown" } else { gov }, if gov == "powersave" { WARN } else { GOOD }, |_| {});
            if gov == "powersave" {
                caption(ui, "The powersave governor holds clocks down between frames. For racing: sudo cpupower frequency-set -g performance (or schedutil).");
            }
            if let Some(lo) = &he.lmu_launch_options {
                let wiv = lo.contains("wivrn") || lo.contains("xrizer");
                status_row(ui, "LMU launch options", if lo.is_empty() { "(none)" } else { lo }, if wiv && !wivrn { WARN } else { GOOD }, |_| {});
                if wiv && !wivrn {
                    caption(ui, "Those point LMU at WiVRn. For ALVR + SteamVR, clear them in Steam > LMU > Properties > Launch Options.");
                } else if !wiv && wivrn && !lo.is_empty() {
                    caption(ui, "For WiVRn, LMU's launch options normally need PRESSURE_VESSEL_FILESYSTEMS_RW=$XDG_RUNTIME_DIR/wivrn/comp_ipc %command%");
                }
            }
        });
        for a in act {
            self.ctl.send(a);
        }
    }

    fn quality_card(&mut self, ui: &mut Ui, st: &State) {
        if self.wivrn() {
            return;
        }
        let mut pick: Option<Preset> = None;
        card(ui, "ALVR quality", |ui| {
            if st.alvr_running {
                pill(ui, "stop ALVR to change", WARN);
            }
        }, |ui| {
            caption(ui, "Over the cable there's bandwidth to spare, so bitrate goes high and the frame rate stays at 72. Applied to ALVR's settings file; its own dashboard shows the result.");
            for p in [Preset::Smooth, Preset::Balanced, Preset::Sharp] {
                ui.horizontal(|ui| {
                    if button(ui, p.name(), if p == Preset::Balanced { Btn::Primary } else { Btn::Soft }, false).clicked() {
                        pick = Some(p);
                    }
                    ui.add(egui::Label::new(RichText::new(p.blurb()).size(12.5).color(muted())).wrap());
                });
            }
            if !st.alvr_session {
                caption(ui, "ALVR hasn't written its settings yet: start it once and close it, then pick a preset.");
            }
        });
        if let Some(p) = pick {
            self.ctl.send(Cmd::AlvrPreset(p));
        }
    }

    fn log_card(&mut self, ui: &mut Ui, st: &State) {
        card(ui, "What happened", |ui| {
            if ui.link(RichText::new("refresh").size(12.5).color(muted())).clicked() {
                self.ctl.send(Cmd::Refresh);
            }
        }, |ui| {
            egui::ScrollArea::vertical().id_salt("lines").max_height(170.0).stick_to_bottom(true).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if st.lines.is_empty() {
                    caption(ui, "Nothing yet.");
                }
                for l in &st.lines {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&l.time).size(12.0).color(faint()));
                        ui.add(egui::Label::new(RichText::new(&l.text).size(13.5).color(if l.bad { BAD } else { TEXT })).wrap());
                    });
                }
            });
            if !st.log.is_empty() {
                section(ui, &format!("{} log", if self.wivrn() { "WiVRn" } else { "ALVR" }));
                caption(ui, &st.log_from);
                egui::Frame::new().fill(mix(CARD, Color32::BLACK, 0x40)).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(10)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for l in &st.log {
                        let bad = l.contains("ERROR") || l.contains("error") || l.contains("WARN");
                        ui.label(RichText::new(l).font(FontId::monospace(11.5)).color(if bad { WARN } else { muted() }));
                    }
                });
            }
        });
    }

    fn settings_card(&mut self, ui: &mut Ui, st: &State) {
        let mut changed = false;
        let s = &mut self.s;
        let new_app = &mut self.new_app;
        card(ui, "Settings", |_| {}, |ui| {
            section(ui, "Streamer");
            ui.horizontal(|ui| {
                for (st_, label, help) in [(Streamer::Alvr, "ALVR + SteamVR", "Beat Saber and everything else works here too."), (Streamer::Wivrn, "WiVRn", "Lighter, but Beat Saber doesn't work and it's been unreliable lately.")] {
                    let on = s.streamer == st_;
                    if ui.add(egui::SelectableLabel::new(on, RichText::new(label).font(semi(14.0)))).on_hover_text(help).clicked() && !on {
                        s.streamer = st_;
                        changed = true;
                    }
                }
            });
            changed |= switch_row(ui, "Keep the USB link alive", "Re-makes the port forwards every few seconds if the cable blips.", &mut s.keep_link);
            section(ui, "Commands");
            caption(ui, "Leave a command empty to use what was found automatically.");
            for (label, val, found) in [("ALVR", &mut s.alvr_cmd, st.alvr.note.clone()), ("WiVRn", &mut s.wivrn_cmd, st.wivrn.note.clone())] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(label).color(muted()));
                    if entry(ui, val, &found, ui.available_width() - 20.0).lost_focus() {
                        changed = true;
                    }
                });
            }
            for (label, val) in [("SteamVR", &mut s.steamvr_cmd), ("LMU", &mut s.lmu_cmd)] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(label).color(muted()));
                    if entry(ui, val, "", ui.available_width() - 20.0).lost_focus() {
                        changed = true;
                    }
                });
            }
            section(ui, "More launch buttons");
            let mut remove: Option<usize> = None;
            for (i, (name, cmd, st_)) in s.extra_apps.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(name.as_str()).font(semi(14.0)));
                    ui.label(RichText::new(cmd.as_str()).size(12.5).color(faint()));
                    let is_w = *st_ == Streamer::Wivrn;
                    if ui.add(egui::SelectableLabel::new(!is_w, RichText::new("ALVR").size(12.0))).clicked() {
                        *st_ = Streamer::Alvr;
                        changed = true;
                    }
                    if ui.add(egui::SelectableLabel::new(is_w, RichText::new("WiVRn").size(12.0))).clicked() {
                        *st_ = Streamer::Wivrn;
                        changed = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.link(RichText::new("remove").size(12.5).color(muted())).clicked() {
                            remove = Some(i);
                        }
                    });
                });
            }
            if let Some(i) = remove {
                s.extra_apps.remove(i);
                changed = true;
            }
            ui.horizontal(|ui| {
                entry(ui, &mut new_app.0, "Name", 110.0);
                entry(ui, &mut new_app.1, "Command, e.g. steam steam://rungameid/620980", ui.available_width() - 90.0);
                if button(ui, "Add", Btn::Soft, true).clicked() && !new_app.0.trim().is_empty() && !new_app.1.trim().is_empty() {
                    s.extra_apps.push((new_app.0.trim().into(), new_app.1.trim().into(), s.streamer));
                    new_app.0.clear();
                    new_app.1.clear();
                    changed = true;
                }
            });
            changed |= switch_row(ui, "Always on top", "", &mut s.always_on_top);
        });
        if changed {
            self.push();
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let st = self.ctl.state.lock().unwrap().clone();
        if self.applied_top != Some(self.s.always_on_top) {
            self.applied_top = Some(self.s.always_on_top);
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.s.always_on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal }));
        }
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ctx, |ui| {
            let r = ui.max_rect();
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(r.left_top(), BG2);
            mesh.colored_vertex(r.right_top(), BG);
            mesh.colored_vertex(r.right_bottom(), BG2);
            mesh.colored_vertex(r.left_bottom(), BG);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            ui.painter().add(egui::Shape::mesh(mesh));
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let w = ui.available_width().min(640.0);
                let pad = ((ui.available_width() - w) / 2.0).max(0.0) + 16.0;
                egui::Frame::new().inner_margin(Margin { left: pad as i8, right: pad as i8, top: 16, bottom: 16 }).show(ui, |ui| {
                    self.header(ui, &st);
                    self.go_card(ui, &st);
                    self.headset_card(ui, &st);
                    self.quality_card(ui, &st);
                    self.log_card(ui, &st);
                    self.settings_card(ui, &st);
                    ui.vertical_centered(|ui| ui.label(RichText::new(format!("VR Garage {VERSION} · streams through ALVR or WiVRn; this only drives them")).size(11.5).color(faint())));
                });
            });
        });
        if self.dirty && self.last_save.elapsed() > Duration::from_millis(700) && !ctx.input(|i| i.pointer.any_down()) {
            self.dirty = false;
            self.last_save = Instant::now();
            self.s.save();
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.s.save();
        self.ctl.send(Cmd::Quit);
    }
}
