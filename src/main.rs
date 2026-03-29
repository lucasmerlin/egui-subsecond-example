mod my_component;

use crate::my_component::MyComponent;
use eframe::{CreationContext, Frame, NativeOptions, egui};
use eframe::egui::Ui;
use std::sync::{Arc, OnceLock};
use workspace_crate::workspace_crate_ui;

/// Оригинальный адрес workspace_crate_ui из бинарника, взятый до первого патча.
/// После патча fn pointer через GOT .so указывает на .so-шный адрес,
/// а jump table содержит маппинг original→new. Поэтому нужен оригинальный адрес.
static WORKSPACE_UI_ORIG_PTR: OnceLock<u64> = OnceLock::new();

#[derive(serde::Deserialize)]
struct HotReloadMsg {
    jump_table: Option<subsecond::JumpTable>,
    for_pid: Option<u32>,
}

#[derive(serde::Deserialize)]
enum DevserverMsg {
    HotReload(HotReloadMsg),
    #[serde(other)]
    Other,
}

/// Connect to the dx devserver and apply subsecond hotpatches.
/// Reimplemented without dioxus-devtools to avoid pulling in the full Dioxus stack.
/// Mirrors the logic from dioxus-devtools::connect_subsecond().
fn connect_subsecond() {
    let Some(endpoint) = dioxus_cli_config::devserver_ws_endpoint() else {
        return;
    };

    std::thread::spawn(move || {
        let uri = format!(
            "{endpoint}?aslr_reference={}&build_id={}&pid={}",
            subsecond::aslr_reference(),
            dioxus_cli_config::build_id(),
            std::process::id()
        );

        let (mut websocket, _) = match tungstenite::connect(uri) {
            Ok(v) => v,
            Err(_) => return,
        };

        while let Ok(msg) = websocket.read() {
            if let tungstenite::Message::Text(text) = msg {
                if let Ok(DevserverMsg::HotReload(msg)) = serde_json::from_str(&text) {
                    if msg.for_pid == Some(std::process::id()) {
                        if let Some(jumptable) = msg.jump_table {
                            unsafe { subsecond::apply_patch(jumptable).unwrap() };
                        }
                    }
                }
            }
        }
    });
}

fn main() -> eframe::Result {
    connect_subsecond();

    subsecond::call(|| {
        eframe::run_native(
            "subsecond example",
            NativeOptions::default(),
            Box::new(|cc| Ok(Box::new(App::new(cc)))),
        )
    })
}

/// Вызывает workspace_crate_ui через прямой lookup в jump table.
/// OnceLock хранит оригинальный адрес fn pointer из бинарника (до первого патча).
/// После патча jump table содержит original→new маппинг, и мы вызываем новую версию.
fn call_workspace_ui(ui: &mut egui::Ui) {
    let orig_ptr = *WORKSPACE_UI_ORIG_PTR.get_or_init(|| {
        workspace_crate_ui as *const () as u64
    });
    let fn_ptr: fn(&mut egui::Ui) = unsafe {
        if let Some(jt) = subsecond::get_jump_table() {
            if let Some(&new_addr) = jt.map.get(&orig_ptr) {
                std::mem::transmute::<u64, fn(&mut egui::Ui)>(new_addr)
            } else {
                workspace_crate_ui
            }
        } else {
            workspace_crate_ui
        }
    };
    // catch_unwind: panic в workspace crate не убивает приложение,
    // можно исправить код и следующий патч подхватится.
    let ui_ptr = ui as *mut egui::Ui;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        fn_ptr(unsafe { &mut *ui_ptr });
    }));
    if let Err(e) = result {
        let msg = if let Some(s) = e.downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = e.downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic".to_string()
        };
        ui.colored_label(egui::Color32::RED, format!("workspace panic: {msg}"));
    }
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

    // subsecond_fn содержит весь hot-patchable UI.
    // Вызывается из App::ui через subsecond::call — не должна сама оборачиваться в call,
    // иначе при патче workspace крейта возникает двойная вложенность HotFn и SIGSEGV.
    fn subsecond_fn(&mut self, ui: &mut Ui, _frame: &mut Frame) {
        ui.ctx().all_styles_mut(|style| {
            style.spacing.button_padding = egui::vec2(20.0, 10.0);
        });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            ui.label("Egui hotpatch example");
            ui.add(egui::TextEdit::singleline(&mut "Type here...".to_string()));

            if ui.button("Click me!").clicked() {
                println!("Button clicked!");
            }

            const WINDOWS: usize = 1;
            let ctx = ui.ctx().clone();
            for i in 0..WINDOWS {
                egui::Window::new(format!("Window {}", i + 1)).show(&ctx, |ui| {
                    self.component.ui(ui);
                });
            }

            // workspace крейт — прямой lookup в jump table.
            // HotFn не работает: после патча tip crate fn pointer через GOT .so
            // даёт .so-шный адрес, а jump table маппит original→new.
            call_workspace_ui(ui);
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut Frame) {
        subsecond::call(|| {
            self.subsecond_fn(ui, frame);
        });
    }
}
