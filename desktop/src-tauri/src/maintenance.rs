use std::{path::PathBuf, process::Command, sync::Mutex, time::Duration};

use tauri::{
    utils::{config::BundleType, platform::bundle_type},
    AppHandle, Manager, State,
};
use tauri_plugin_updater::{Update, UpdaterExt};
use windows_sys::{
    core::w, Win32::System::ApplicationInstallationAndServicing::MsiEnumRelatedProductsW,
};

#[derive(Default)]
pub struct Updates {
    checking: tokio::sync::Mutex<()>,
    pending: Mutex<Option<(Update, Vec<u8>)>>,
}

fn valid_asset(version: &str, url: &str, msi: bool) -> bool {
    let suffix = if msi { "_en-US.msi" } else { "-setup.exe" };
    url == format!("https://github.com/MinQuan-kun/TodoApp/releases/download/desktop-v{version}/TodoApp_{version}_x64{suffix}")
}

#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    state: State<'_, Updates>,
) -> Result<Option<String>, String> {
    // Only one download at a time. Quitting never waits on a network request.
    let _checking = state.checking.lock().await;
    if let Some((update, _)) = state.pending.lock().unwrap().as_ref() {
        return Ok(Some(update.version.clone()));
    }
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|_| "Không thể khởi tạo trình cập nhật.")?;
    let Some(update) = updater
        .check()
        .await
        .map_err(|_| "Chưa thể kiểm tra GitHub. Hãy kiểm tra kết nối và thử lại.")?
    else {
        return Ok(None);
    };
    let msi = matches!(bundle_type(), Some(BundleType::Msi));
    if !valid_asset(&update.version, update.download_url.as_str(), msi) {
        return Err("Nguồn hoặc định dạng bộ cài không hợp lệ.".into());
    }
    // Tauri checks the signature and signed version before returning the bytes.
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|_| "Không tải hoặc xác minh được bản cập nhật. Hãy thử lại sau.")?;
    let version = update.version.clone();
    *state.pending.lock().unwrap() = Some((update, bytes));
    Ok(Some(version))
}

pub fn install(app: &AppHandle, restart: bool) -> Result<(), String> {
    let state = app.state::<Updates>();
    let pending = state.pending.lock().unwrap().take();
    if let Some((update, bytes)) = pending {
        update
            .restart_after_install(restart)
            .install(bytes)
            .map_err(|_| "Không thể cài bản cập nhật. Hãy kiểm tra cập nhật lại.".to_string())?;
    } else if restart {
        return Err("Chưa có bản cập nhật sẵn sàng.".into());
    }
    Ok(())
}

#[tauri::command]
pub fn install_update(app: AppHandle) -> Result<(), String> {
    install(&app, true)
}

fn msi_product() -> Option<String> {
    // The UpgradeCode is fixed in tauri.conf.json. ProductCode changes on every build.
    let upgrade = w!("{E93090B4-1DDA-5DD0-8C24-5D080B7B812E}");
    let mut code = [0u16; 39];
    let mut extra = [0u16; 39];
    // SAFETY: the upgrade GUID is NUL-terminated and each output holds 38 characters plus NUL.
    unsafe {
        if MsiEnumRelatedProductsW(upgrade, 0, 0, code.as_mut_ptr()) != 0
            || MsiEnumRelatedProductsW(upgrade, 0, 1, extra.as_mut_ptr()) != 259
        // ERROR_NO_MORE_ITEMS
        {
            return None;
        }
    }
    String::from_utf16(&code[..38]).ok()
}

#[tauri::command]
pub fn uninstall(app: AppHandle) -> Result<(), String> {
    let windows = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Không tìm thấy Windows.")?);
    let command = match bundle_type() {
        Some(BundleType::Nsis) => std::env::current_exe()
            .ok()
            .map(|exe| exe.with_file_name("uninstall.exe"))
            .filter(|path| path.is_file())
            .map(Command::new),
        Some(BundleType::Msi) => msi_product().map(|code| {
            let mut cmd = Command::new(windows.join("System32/msiexec.exe"));
            cmd.args(["/x", &code]);
            cmd
        }),
        _ => None,
    };
    // Always use the interactive uninstaller. If registration is ambiguous let Windows list the apps.
    command
        .unwrap_or_else(|| {
            let mut settings = Command::new(windows.join("explorer.exe"));
            settings.arg("ms-settings:appsfeatures");
            settings
        })
        .spawn()
        .map_err(|_| "Hãy thoát TodoApp rồi gỡ trong Cài đặt → Ứng dụng của Windows.")?;
    // Deliberately bypass the tray's install-on-quit action.
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "downloads both signed Windows installers or verifies a staged release"]
    fn verify_published_update() {
        let app = tauri::test::mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(tauri::generate_context!())
            .unwrap();
        tauri::async_runtime::block_on(async {
            for kind in ["nsis", "msi"] {
                let updater = app
                    .updater_builder()
                    .target(format!("windows-x86_64-{kind}"))
                    .version_comparator(|_, _| true)
                    .timeout(Duration::from_secs(120))
                    .build()
                    .unwrap();
                let staged = std::env::var_os("TODOAPP_STAGED_FEED").map(PathBuf::from);
                let update = if let Some(path) = &staged {
                    let manifest = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
                    updater.restore_update(manifest).unwrap().unwrap()
                } else {
                    updater.check().await.unwrap().unwrap()
                };
                assert_eq!(update.version, env!("CARGO_PKG_VERSION"));
                assert!(valid_asset(
                    &update.version,
                    update.download_url.as_str(),
                    kind == "msi"
                ));
                let bytes = if let Some(path) = staged {
                    let name = update
                        .download_url
                        .path_segments()
                        .unwrap()
                        .next_back()
                        .unwrap();
                    std::fs::read(path.with_file_name(name)).unwrap()
                } else {
                    update.download(|_, _| {}, || {}).await.unwrap()
                };
                update.verify(&bytes).unwrap();
                println!("Verified {kind} {} ({} bytes)", update.version, bytes.len());
                assert!(app
                    .updater()
                    .unwrap()
                    .restore_update(update.raw_json)
                    .unwrap()
                    .is_none());
            }
        });
    }

    #[test]
    fn release_assets_match_version_and_installer() {
        let base = "https://github.com/MinQuan-kun/TodoApp/releases/download/desktop-v3.1.0/TodoApp_3.1.0_x64";
        let exe = format!("{base}-setup.exe");
        let msi = format!("{base}_en-US.msi");
        assert!(valid_asset("3.1.0", &exe, false));
        assert!(valid_asset("3.1.0", &msi, true));
        assert!(!valid_asset("3.1.0", &exe, true));
        assert!(!valid_asset("3.1.0", &msi, false));
        assert!(!valid_asset("3.2.0", &exe, false));
        assert!(!valid_asset(
            "3.1.0",
            &exe.replace("https:", "http:"),
            false
        ));
    }
}
