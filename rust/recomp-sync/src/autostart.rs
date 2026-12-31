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
#[cfg(windows)]
fn autostart_in(root: winreg::HKEY) -> bool {
    use winreg::enums::*;
    use winreg::RegKey;
    RegKey::predef(root)
        .open_subkey_with_flags(RUN_KEY, KEY_READ)
        .map(|key| key.get_value::<String, _>(APP_NAME).is_ok())
        .unwrap_or(false)
}

pub fn get_autostart() -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        autostart_in(HKEY_CURRENT_USER) || autostart_in(HKEY_LOCAL_MACHINE)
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
            if autostart_in(HKEY_LOCAL_MACHINE) {
                // Escopo todos os usuarios ja tem a entrada: apagar a
                // duplicada do usuario atual para o boot nao lancar
                // duas copias. A entrada HKLM fica como a oficial.
                let _ = key.delete_value(APP_NAME);
                return true;
            }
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

/// Autocura no arranque: se HKLM e HKCU tiverem a entrada ao mesmo
/// tempo, fica so a de todos os usuarios. Sem entrada HKLM, nada muda.
pub fn reconcile_autostart() {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        use winreg::RegKey;
        if autostart_in(HKEY_LOCAL_MACHINE) && autostart_in(HKEY_CURRENT_USER) {
            if let Ok((key, _)) =
                RegKey::predef(HKEY_CURRENT_USER).create_subkey_with_flags(RUN_KEY, KEY_WRITE)
            {
                let _ = key.delete_value(APP_NAME);
            }
        }
    }
}
