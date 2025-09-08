pub fn workspace_crate_ui(ui: &mut egui::Ui) {
    subsecond::call(|| {
        ui.label("I am from a separate crate!");
    });
}
