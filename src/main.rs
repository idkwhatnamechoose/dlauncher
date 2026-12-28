struct TestApp {
    counter: i32,
}

impl eframe::App for TestApp {
    fn update(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
        ui.label(egui::RichText::new("Hello from egui!"));
    }
}

fn main() {
    let native_options = eframe::NativeOptions::default();
    eframe::run_native(
        "Test",
        native_options,
        Box::new(|_cc| Box::new(TestApp { counter: 0 })),
    )
    .unwrap();
}
