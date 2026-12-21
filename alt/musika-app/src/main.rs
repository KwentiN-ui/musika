use musika_app::App;

struct Shell(App);

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.ui(ui);
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 760.0]).with_title("Musika"),
        ..Default::default()
    };
    eframe::run_native("Musika", opts, Box::new(|_cc| Ok(Box::new(Shell(App::new(true))))))
}
