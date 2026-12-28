//! DLAUNCHER - Минимальный тест egui 0.31

use eframe::egui;

struct MyApp {
    counter: i32,
}

impl eframe::App for MyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("DLauncher Test");
            ui.label("If you see this, egui works!");
            if ui.button("Increment").clicked() {
                self.counter += 1;
            }
            ui.label(format!("Counter: {}", self.counter));
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions::default();
    eframe::run_native("DLauncher", options, Box::new(|_cc| Ok(Box::new(MyApp::default()))))
}
