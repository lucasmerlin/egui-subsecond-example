mod my_component;

use crate::my_component::MyComponent;
use eframe::egui::{Context, Ui};
use eframe::{CreationContext, Frame, NativeOptions, egui};
use std::sync::Arc;
use workspace_crate::workspace_crate_ui;

fn main() -> eframe::Result {
    dioxus_devtools::connect_subsecond();

    subsecond::call(|| {
        eframe::run_native(
            "subsecond example",
            NativeOptions::default(),
            Box::new(|cc| Ok(Box::new(App::new(cc)))),
        )
    })
}

struct App {
    component: MyComponent,
}

impl App {
    fn new(cc: &CreationContext) -> Self {
        {
            let ctx = cc.egui_ctx.clone();
            subsecond::register_handler(Arc::new(move || ctx.request_repaint()));
        }
        Self {
            component: MyComponent::default(),
        }
    }

    fn subsecond_fn(&mut self, ctx: &Context) {
        subsecond::call(|| {
            ctx.all_styles_mut(|style| {
                style.spacing.button_padding = egui::vec2(20.0, 10.0);
            });

            egui::CentralPanel::default().show(ctx, |ui| {
                ui.label("Egui  123");
                ui.add(egui::TextEdit::singleline(&mut "Type here...".to_string()));

                if ui.button("Click me!").clicked() {
                    println!("Button clicked!");
                }

                const WINDOWS: usize = 1;

                for i in 0..WINDOWS {
                    egui::Window::new(format!("Window {}", i + 1)).show(ctx, |ui| {
                        self.component.ui(ui);
                    });
                }

                // Hotpatching of workspace crates is unfortunately not supported yet :(
                workspace_crate_ui(ui);
            });
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, frame: &mut Frame) {
        subsecond::call(|| {
            self.subsecond_fn(ctx);
        });
    }
}
