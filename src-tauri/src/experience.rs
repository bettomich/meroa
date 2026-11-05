use std::sync::{
    atomic::{AtomicBool, Ordering},
    OnceLock,
};
use tauri::{AppHandle, Manager};

#[derive(Default)]
pub struct ExperienceStore(pub AtomicBool);

#[tauri::command]
pub fn system_language() -> &'static str {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        if unsafe { GetUserDefaultUILanguage() } & 0x03ff == 0x10 {
            return "it";
        }
    }
    "en"
}

pub fn text(language: &str, key: &str) -> String {
    static EN: OnceLock<serde_json::Value> = OnceLock::new();
    static IT: OnceLock<serde_json::Value> = OnceLock::new();
    let en = EN.get_or_init(|| {
        serde_json::from_str(include_str!("../../src/locales/en.json")).expect("English dictionary")
    });
    let it = IT.get_or_init(|| {
        serde_json::from_str(include_str!("../../src/locales/it.json")).expect("Italian dictionary")
    });
    let pointer = format!("/{}", key.replace('.', "/"));
    (if language == "it" {
        it.pointer(&pointer)
    } else {
        en.pointer(&pointer)
    })
    .or_else(|| en.pointer(&pointer))
    .and_then(serde_json::Value::as_str)
    .unwrap_or(key)
    .into()
}

#[tauri::command]
pub fn set_onboarding_active(app: AppHandle, active: bool) -> Result<(), String> {
    app.state::<ExperienceStore>()
        .0
        .store(active, Ordering::Release);
    let window = app.get_webview_window("main").ok_or("connection.error")?;
    window
        .set_skip_taskbar(!active)
        .map_err(|_| "connection.error")?;
    window
        .set_always_on_top(!active)
        .map_err(|_| "connection.error")?;
    if active {
        let _ = window.center();
        let _ = window.show();
        let _ = window.set_focus();
    }
    Ok(())
}
