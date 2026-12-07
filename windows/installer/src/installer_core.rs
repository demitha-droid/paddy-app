use std::fs;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use flate2::read::GzDecoder;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const UNINSTALL_REG_KEY: &str =
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\PaddyStore";

pub const APP_VERSION: &str = "1.16.0";
pub const EXE_NAME: &str = "PaddyStore.exe";
pub const UNINSTALLER_NAME: &str = "Uninstall.exe";

#[derive(Debug, Clone)]
pub struct InstallOptions {
    pub install_dir: PathBuf,
    pub create_desktop_shortcut: bool,
    pub create_start_menu_shortcut: bool,
}

pub fn default_install_dir() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local_app_data)
            .join("Programs")
            .join("PaddyStore");
    }
    PathBuf::from(r"C:\PaddyStore")
}

pub fn user_data_dir() -> PathBuf {
    if let Some(proj) = directories::ProjectDirs::from("com", "temple", "PaddyStore") {
        return proj.data_local_dir().to_path_buf();
    }
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local_app_data)
            .join("temple")
            .join("PaddyStore");
    }
    PathBuf::from("PaddyStoreData")
}

pub fn desktop_shortcut_path() -> Option<PathBuf> {
    if let Some(ud) = directories::UserDirs::new() {
        if let Some(desk) = ud.desktop_dir() {
            return Some(desk.join("Paddy Store.lnk"));
        }
    }
    std::env::var_os("USERPROFILE")
        .map(|p| PathBuf::from(p).join("Desktop").join("Paddy Store.lnk"))
}

pub fn start_menu_folder() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| {
        PathBuf::from(p)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Paddy Store")
    })
}

pub fn decompress_payload(gz_bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut decoder = GzDecoder::new(gz_bytes);
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| format!("Failed to decompress installer payload: {}", e))?;
    Ok(out)
}

pub fn write_binary_atomic(dest: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create folder {}: {}", parent.display(), e))?;
    }
    let tmp = dest.with_extension("exe.tmp");
    {
        let mut f =
            fs::File::create(&tmp).map_err(|e| format!("Cannot write {}: {}", tmp.display(), e))?;
        f.write_all(data)
            .map_err(|e| format!("Write error on {}: {}", tmp.display(), e))?;
        f.flush().ok();
    }
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&tmp, dest).map_err(|e| {
        format!(
            "Failed to replace {} (is Paddy Store currently running?): {}",
            dest.display(),
            e
        )
    })?;
    Ok(())
}

pub fn run_install(gz_payload: &[u8], opts: &InstallOptions) -> Result<PathBuf, String> {
    // Best-effort close any running instance before replacing binary
    let _ = Command::new("taskkill")
        .args(["/IM", EXE_NAME, "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let exe_bytes = decompress_payload(gz_payload)?;
    let exe_path = opts.install_dir.join(EXE_NAME);
    write_binary_atomic(&exe_path, &exe_bytes)?;

    let uninstaller_path = opts.install_dir.join(UNINSTALLER_NAME);
    if let Ok(self_exe) = std::env::current_exe() {
        if self_exe != uninstaller_path {
            if let Ok(self_bytes) = fs::read(&self_exe) {
                let _ = write_binary_atomic(&uninstaller_path, &self_bytes);
            }
        }
    }

    let size_kb = (exe_bytes.len() / 1024).max(1) as u64;
    register_uninstall_entry(&opts.install_dir, &exe_path, &uninstaller_path, size_kb)?;

    if opts.create_desktop_shortcut {
        if let Some(lnk) = desktop_shortcut_path() {
            create_shortcut(&lnk, &exe_path, &opts.install_dir, "", "Paddy Store Grain Ledger")?;
        }
    }

    if opts.create_start_menu_shortcut {
        if let Some(dir) = start_menu_folder() {
            fs::create_dir_all(&dir).map_err(|e| format!("Create Start Menu dir failed: {}", e))?;
            create_shortcut(
                &dir.join("Paddy Store.lnk"),
                &exe_path,
                &opts.install_dir,
                "",
                "Paddy Store Grain Ledger",
            )?;
            create_shortcut(
                &dir.join("Uninstall Paddy Store.lnk"),
                &uninstaller_path,
                &opts.install_dir,
                "--uninstall",
                "Uninstall Paddy Store",
            )?;
        }
    }

    Ok(exe_path)
}

pub fn run_uninstall(install_dir: &Path, delete_user_data: bool) -> Result<(), String> {
    let _ = Command::new("taskkill")
        .args(["/IM", EXE_NAME, "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    if let Some(lnk) = desktop_shortcut_path() {
        let _ = fs::remove_file(lnk);
    }
    if let Some(sm) = start_menu_folder() {
        let _ = fs::remove_dir_all(sm);
    }
    let _ = Command::new("reg")
        .args(["delete", UNINSTALL_REG_KEY, "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let exe_path = install_dir.join(EXE_NAME);
    if exe_path.exists() {
        fs::remove_file(&exe_path)
            .map_err(|e| format!("Failed to remove {}: {}", exe_path.display(), e))?;
    }

    if delete_user_data {
        let data = user_data_dir();
        if data.exists() {
            let _ = fs::remove_dir_all(&data);
        }
    }

    // Schedule removal of Uninstall.exe and install_dir after this process exits.
    if install_dir.exists() {
        let dir_str = install_dir.to_string_lossy().replace('"', "");
        let cmd_script = format!(
            "ping 127.0.0.1 -n 3 >nul & rmdir /s /q \"{}\"",
            dir_str
        );
        let _ = Command::new("cmd")
            .args(["/C", &cmd_script])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    Ok(())
}

fn register_uninstall_entry(
    install_dir: &Path,
    exe_path: &Path,
    uninstaller_path: &Path,
    size_kb: u64,
) -> Result<(), String> {
    let uninstall_cmd = format!("\"{}\" --uninstall", uninstaller_path.display());
    let entries: [(&str, &str, String); 8] = [
        ("DisplayName", "REG_SZ", "Paddy Store".to_string()),
        ("DisplayVersion", "REG_SZ", APP_VERSION.to_string()),
        ("Publisher", "REG_SZ", "Temple Paddy Store".to_string()),
        ("DisplayIcon", "REG_SZ", exe_path.display().to_string()),
        ("InstallLocation", "REG_SZ", install_dir.display().to_string()),
        ("UninstallString", "REG_SZ", uninstall_cmd),
        ("EstimatedSize", "REG_DWORD", size_kb.to_string()),
        ("NoModify", "REG_DWORD", "1".to_string()),
    ];

    for (name, kind, val) in entries {
        let out = Command::new("reg")
            .args(["add", UNINSTALL_REG_KEY, "/v", name, "/t", kind, "/d", &val, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Registry update failed: {}", e))?;
        if !out.status.success() {
            return Err(format!(
                "reg add {} failed: {}",
                name,
                String::from_utf8_lossy(&out.stderr)
            ));
        }
    }
    Ok(())
}

fn create_shortcut(
    lnk_path: &Path,
    target_path: &Path,
    working_dir: &Path,
    args: &str,
    description: &str,
) -> Result<(), String> {
    fn ps_escape(s: &str) -> String {
        s.replace('\'', "''")
    }
    let ps = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $sc = $ws.CreateShortcut('{}'); \
         $sc.TargetPath = '{}'; \
         $sc.WorkingDirectory = '{}'; \
         $sc.IconLocation = '{},0'; \
         $sc.Arguments = '{}'; \
         $sc.Description = '{}'; \
         $sc.Save()",
        ps_escape(&lnk_path.display().to_string()),
        ps_escape(&target_path.display().to_string()),
        ps_escape(&working_dir.display().to_string()),
        ps_escape(&target_path.display().to_string()),
        ps_escape(args),
        ps_escape(description),
    );

    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &ps,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Shortcut helper failed: {}", e))?;
    if !out.status.success() {
        return Err(format!(
            "Failed to create shortcut {}: {}",
            lnk_path.display(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;

    #[test]
    fn test_payload_compress_decompress_and_atomic_write() {
        let sample = b"MZ-TEST-WINDOWS-BINARY-12345";
        let mut enc = GzEncoder::new(Vec::new(), Compression::best());
        enc.write_all(sample).unwrap();
        let gz = enc.finish().unwrap();

        let decoded = decompress_payload(&gz).unwrap();
        assert_eq!(decoded, sample);

        let temp_dir = std::env::temp_dir().join("paddy_store_installer_unit_test");
        let _ = fs::remove_dir_all(&temp_dir);
        let dest = temp_dir.join("PaddyStore.exe");
        write_binary_atomic(&dest, &decoded).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), sample);
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
