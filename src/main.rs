use eframe::egui;

struct MyApp {
    counter: i32,
}

impl eframe::App for MyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint();
        
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("🎮 DLAuncher");
            ui.add_space(20.0);
            ui.label("Тест egui 0.27 с default features");
            ui.add_space(10.0);
            
            if ui.button("Инкрементировать", egui::vec2(150.0, 40.0)).clicked() {
                self.counter += 1;
            }
            
            ui.label(format!("Счётчик: {}", self.counter));
        });
    }
}

fn main() {
    let native_options = eframe::NativeOptions::default();
    eframe::run_native(
        "DLauncher",
        native_options,
        Box::new(|_cc| Box::new(MyApp { counter: 0 })),
    )
    .unwrap();
}
