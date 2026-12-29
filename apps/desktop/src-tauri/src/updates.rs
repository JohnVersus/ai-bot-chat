use serde::Serialize;
use std::process::{Command, Stdio};

const RELEASES_URL: &str = "https://github.com/JohnVersus/ai-bot-chat/releases";

#[derive(Serialize)]
pub struct UpdateInfo {
    version: String,
    can_install: bool,
}

fn supports_in_app_updates(
    os: &str,
    bundle: Option<&tauri::utils::config::BundleType>,
    has_appimage: bool,
) -> bool {
    use tauri::utils::config::BundleType;
    match os {
        "linux" => {
            has_appimage
                && !matches!(
                    bundle,
                    Some(BundleType::Deb | BundleType::Rpm | BundleType::Pacman)
                )
        }
        "macos" | "windows" => true,
        _ => false,
    }
}

#[tauri::command]
pub fn get_update_info(app: tauri::AppHandle) -> UpdateInfo {
    let bundle = tauri::utils::platform::bundle_type();
    let has_appimage = std::env::var_os("APPIMAGE")
        .map(|p| !p.is_empty() && std::path::Path::new(&p).is_file())
        .unwrap_or(false);
    UpdateInfo {
        version: app.package_info().version.to_string(),
        can_install: supports_in_app_updates(std::env::consts::OS, bundle.as_ref(), has_appimage),
    }
}

fn release_url(version: Option<&str>) -> Result<String, String> {
    match version {
        None => Ok(RELEASES_URL.to_string()),
        Some(v) => {
            let parts: Vec<&str> = v.split('.').collect();
            if parts.len() == 3
                && parts.iter().all(|p| {
                    !p.is_empty() && p.len() <= 10 && p.bytes().all(|b| b.is_ascii_digit())
                })
            {
                Ok(format!("{RELEASES_URL}/tag/desktop-v{v}"))
            } else {
                Err("Invalid release version.".to_string())
            }
        }
    }
}

#[tauri::command]
pub fn open_release_page(version: Option<String>) -> Result<(), String> {
    let url = release_url(version.as_deref())?;
    #[cfg(target_os = "macos")]
    let mut command = Command::new("/usr/bin/open");
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut c = Command::new("xdg-open");
        // AppImages can inject library paths that interfere with the system browser.
        if std::env::var_os("APPDIR").is_some() {
            match std::env::var_os("LD_LIBRARY_PATH_ORIG") {
                Some(orig) => {
                    c.env("LD_LIBRARY_PATH", orig);
                }
                None => {
                    if std::env::var_os("APPIMAGE").is_some() {
                        c.env_remove("LD_LIBRARY_PATH");
                    }
                }
            }
        }
        c
    };
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    return {
        let _ = url;
        Err("Could not open the releases page. Open it in your browser.".to_string())
    };

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        let mut child = command
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Could not open the releases page: {e}"))?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::utils::config::BundleType;

    #[test]
    fn linux_updates_only_appimages() {
        assert!(supports_in_app_updates(
            "linux",
            Some(&BundleType::AppImage),
            true
        ));
        assert!(!supports_in_app_updates(
            "linux",
            Some(&BundleType::AppImage),
            false
        ));
        assert!(!supports_in_app_updates(
            "linux",
            Some(&BundleType::Deb),
            false
        ));
        assert!(!supports_in_app_updates(
            "linux",
            Some(&BundleType::Rpm),
            false
        ));
        assert!(!supports_in_app_updates(
            "linux",
            Some(&BundleType::Deb),
            true
        ));
        assert!(!supports_in_app_updates("linux", None, false));
        assert!(supports_in_app_updates(
            "macos",
            Some(&BundleType::App),
            false
        ));
    }

    #[test]
    fn release_links_are_restricted() {
        assert_eq!(release_url(None).unwrap(), RELEASES_URL);
        assert_eq!(
            release_url(Some("0.1.2")).unwrap(),
            format!("{RELEASES_URL}/tag/desktop-v0.1.2")
        );
        assert!(release_url(Some("../other")).is_err());
        assert!(release_url(Some("0.1.2/../../x")).is_err());
        assert!(release_url(Some("")).is_err());
    }
}
