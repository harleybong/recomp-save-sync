//! Iniciar com o Windows — port de `autostart.py` da versão antiga em Python.
//!
//! Chave Run do registo (HKCU): é um valor só, criado e apagado por
//! código, sem precisar de criar atalhos .lnk (que exigem COM). O
//! comando lançado inclui `--tray`, por isso o app arranca ESCONDIDO
//! na bandeja, sem abrir a janela ao iniciar sessão.
//!
//! Só funciona no Windows; noutros sistemas as funções são no-ops que
//! devolvem `false` (o app não falha fora do Windows).

pub const APP_NAME: &str = "RecompSaveSync";
#[cfg(windows)]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn is_windows() -> bool {
    cfg!(windows)
}

/// `true` se a entrada de arranque automático existe, no escopo
/// do usuário atual (HKCU, escrita pelo app) ou no de todos os
/// usuários (HKLM, escrita pelo instalador em modo todos).
pub fn get_autostart() -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        use winreg::RegKey;
        [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].iter().any(|root| {
            RegKey::predef(*root)
                .open_subkey_with_flags(RUN_KEY, KEY_READ)
                .map(|key| key.get_value::<String, _>(APP_NAME).is_ok())
                .unwrap_or(false)
        })
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Cria (`enable=true`) ou apaga (`enable=false`) a entrada Run.
/// Devolve `true` se correu bem. `command` é a linha de comando
/// completa, ex.: `"C:\...\Recomp-Save-Sync.exe" --tray`.
pub fn set_autostart(enable: bool, command: &str) -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        use winreg::RegKey;
        let Ok(hkcu) =
            RegKey::predef(HKEY_CURRENT_USER).create_subkey_with_flags(RUN_KEY, KEY_WRITE)
        else {
            return false;
        };
        let (key, _) = hkcu;
        if enable {
            key.set_value(APP_NAME, &command.to_string()).is_ok()
        } else {
            // Apagar um valor que não existe não é erro (o Python
            // ignora o `FileNotFoundError`).
            let apagou = match key.delete_value(APP_NAME) {
                Ok(_) => true,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
                Err(_) => false,
            };
            // Entrada de todos os usuários (HKLM) nao se apaga sem
            // administrador: se ela continuar la, o desligar nao
            // valeu de verdade e a interface avisa a falha em vez
            // de mostrar desligado com o arranque ainda ativo.
            apagou && !get_autostart()
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (enable, command);
        false
    }
}
