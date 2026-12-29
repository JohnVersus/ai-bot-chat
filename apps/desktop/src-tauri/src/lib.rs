mod commands;
mod state;
mod updates;

use abc_core::identity::Identity;
use abc_core::storage::Store;
use state::{identity_needs_passphrase, AppState};
use tauri::Manager;
use tokio::sync::Mutex;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    let app_state = AppState::new();

    let builder = tauri::Builder::default().plugin(tauri_plugin_process::init());
    #[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());

    builder
        .manage(app_state)
        .setup(|app| {
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let state = handle.state::<AppState>();
                if Identity::exists(&state.data_dir) && !identity_needs_passphrase(&state.data_dir)
                {
                    if let Ok(id) = Identity::load(&state.data_dir, None) {
                        if let Ok(store) = Store::open(&state.data_dir, id.storage_key) {
                            {
                                let mut guard = state.session.lock().await;
                                guard.identity = Some(id);
                                guard.store = Some(std::sync::Arc::new(Mutex::new(store)));
                            }
                            let _ = state.start_network(handle.clone()).await;
                        }
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_status,
            commands::init_profile,
            commands::unlock_profile,
            commands::lock_profile,
            commands::get_my_id,
            commands::list_conversations,
            commands::add_contact,
            commands::get_messages,
            commands::send_message,
            commands::list_agents,
            commands::save_agent,
            commands::delete_agent,
            commands::update_settings,
            commands::change_passphrase,
            updates::get_update_info,
            updates::open_release_page,
        ])
        .run(tauri::generate_context!())
        .expect("error while running AI Bot Chat desktop application");
}
