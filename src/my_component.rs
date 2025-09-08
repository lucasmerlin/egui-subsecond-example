use eframe::egui;
use eframe::egui::{DragValue, Widget};

#[derive(Debug, Clone, Default)]
pub struct MyComponent {
    name: String,
    number: i32,
}

impl MyComponent {
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        ui.label("My hello 123");
        DragValue::new(&mut self.number).ui(ui);
        ui.text_edit_singleline(&mut self.name);
        if ui.button("Print Name").clicked() {
            println!("Name: {}", self.name);
        }
    }
}
