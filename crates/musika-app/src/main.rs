use musika_app::App;

struct Shell(App);

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.ui(ui);
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 760.0]).with_title("Musika Werkbank"),
        ..Default::default()
    };
    eframe::run_native(
        "Musika Werkbank",
        opts,
        Box::new(|cc| {
            // Fehlende Glyphen sind in egui 0.38 ein Absturz: nur Zeichen aus der Standardschrift verwenden.
            let _ = cc;
            let mut app = App::new(true);
            if let Some(p) = std::env::args().nth(1) {
                app.open_file(std::path::Path::new(&p));
            }
            Ok(Box::new(Shell(app)))
        }),
    )
}
