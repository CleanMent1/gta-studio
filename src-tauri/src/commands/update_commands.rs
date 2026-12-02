//! Atualização do app a partir das releases oficiais no GitHub.
//!
//! O frontend descobre a release nova (API pública do GitHub) e pergunta ao usuário. Aqui só ficam
//! as partes que precisam do sistema: saber se o app foi instalado pelo setup ou roda portátil,
//! baixar o setup oficial e abri-lo, e abrir a página da release no navegador.

use std::path::PathBuf;
use std::process::Command;
use tauri::AppHandle;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// Única origem aceita para downloads e links de atualização.
const RELEASES_PREFIX: &str = "https://github.com/CleanMent1/gta-studio/releases/";
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn exe_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Não foi possível localizar o app: {e}"))?;
    exe.parent()
        .map(PathBuf::from)
        .ok_or_else(|| "Não foi possível localizar a pasta do app.".to_string())
}

/// `"installed"` quando o app veio do setup (há o desinstalador ao lado do exe), senão `"portable"`.
#[tauri::command]
pub fn app_install_kind() -> Result<String, String> {
    let dir = exe_dir()?;
    let installed = dir.join("uninstall.exe").is_file();
    Ok(if installed { "installed" } else { "portable" }.to_string())
}

/// Abre no navegador uma página de release oficial do GTA Studio.
#[tauri::command]
pub fn app_open_release_page(url: String) -> Result<(), String> {
    if !url.starts_with(RELEASES_PREFIX) || url.contains(['"', '\'', ' ', '\n', '\r']) {
        return Err("Endereço de atualização inválido.".into());
    }
    let mut cmd = Command::new("explorer");
    cmd.arg(&url);
    cmd.spawn()
        .map_err(|e| format!("Não foi possível abrir o navegador: {e}"))?;
    Ok(())
}

/// Baixa o setup oficial da release, abre o instalador e fecha o app para ele poder substituir os arquivos.
#[tauri::command]
pub async fn app_update_install(app: AppHandle, url: String, version: String) -> Result<(), String> {
    let download_prefix = format!("{RELEASES_PREFIX}download/");
    let file_name = url.rsplit('/').next().unwrap_or_default().to_string();
    if !url.starts_with(&download_prefix)
        || !file_name.to_ascii_lowercase().ends_with(".exe")
        || url.contains(['"', '\'', ' ', '\n', '\r', '`', '$'])
    {
        return Err("Endereço de atualização inválido.".into());
    }
    let safe_version: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect();
    let target = std::env::temp_dir().join(format!("GTA-Studio-update-{safe_version}-setup.exe"));

    let target_clone = target.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let _ = std::fs::remove_file(&target_clone);
        let ps_script = format!(
            "$ErrorActionPreference = 'Stop'; \
             $ProgressPreference = 'SilentlyContinue'; \
             [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
             Invoke-WebRequest -Uri '{}' -OutFile '{}' -UseBasicParsing -TimeoutSec 300",
            url,
            target_clone.display().to_string().replace('\'', "''"),
        );
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &ps_script]);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let output = cmd
            .output()
            .map_err(|e| format!("Falha ao iniciar o download da atualização: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!("Falha ao baixar a atualização: {stderr}"));
        }
        let size = std::fs::metadata(&target_clone).map(|m| m.len()).unwrap_or(0);
        if size < 1024 * 1024 {
            let _ = std::fs::remove_file(&target_clone);
            return Err("O arquivo baixado da atualização está incompleto.".into());
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("Falha no download da atualização: {e}"))??;

    Command::new(&target)
        .spawn()
        .map_err(|e| format!("Não foi possível abrir o instalador da atualização: {e}"))?;
    app.exit(0);
    Ok(())
}
