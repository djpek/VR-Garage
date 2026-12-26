use std::sync::{Arc, OnceLock};
use vr_garage::control::Control;
use vr_garage::settings::Settings;
use vr_garage::ui::{App, VERSION};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    if has("--version") || has("-V") {
        println!("VR Garage {VERSION}");
        return;
    }
    if has("--help") || has("-h") {
        println!("VR Garage {VERSION}\n\n  vr-garage          open the app\n  vr-garage --demo   pretend everything is installed and plugged in\n  vr-garage --check  print what it can see and exit");
        return;
    }
    if has("--check") {
        let h = vr_garage::probe::headset();
        println!("headset: {h:?}");
        println!("alvr: {:?}", vr_garage::probe::find_alvr());
        println!("wivrn: {:?}", vr_garage::probe::find_wivrn());
        println!("steamvr installed: {}", vr_garage::probe::steamvr_installed());
        println!("openvr runtime: {}", vr_garage::probe::openvr_runtime());
        return;
    }
    let demo = has("--demo");
    let s = Settings::load();
    let slot: Arc<OnceLock<egui::Context>> = Arc::new(OnceLock::new());
    let s2 = slot.clone();
    let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        if let Some(c) = s2.get() {
            c.request_repaint();
        }
    });
    let ctl = Arc::new(Control::start(s.clone(), demo, notify));
    let vp = egui::ViewportBuilder::default().with_title("VR Garage").with_app_id("vr-garage").with_inner_size([600.0, 860.0]).with_min_inner_size([440.0, 460.0]);
    let c2 = ctl.clone();
    let res = eframe::run_native("VR Garage", eframe::NativeOptions { viewport: vp, ..Default::default() }, Box::new(move |cc| {
        let _ = slot.set(cc.egui_ctx.clone());
        Ok(Box::new(App::new(cc, c2, s)))
    }));
    ctl.send(vr_garage::control::Cmd::Quit);
    if let Err(e) = res {
        eprintln!("VR Garage couldn't open its window: {e}");
        std::process::exit(1);
    }
}
