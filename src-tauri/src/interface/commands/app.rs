#[tauri::command]
pub fn app_get_platform() -> String {
    std::env::consts::OS.to_string()
}

#[tauri::command]
pub fn app_resolve_output_dir(out_dir: Option<String>) -> std::result::Result<String, String> {
    let out_dir =
        crate::shared::paths::resolve_output_dir_or_default(out_dir).map_err(|e| e.to_string())?;
    Ok(out_dir.display().to_string())
}

#[tauri::command]
pub fn app_quit(app: tauri::AppHandle) {
    app.exit(0);
}
