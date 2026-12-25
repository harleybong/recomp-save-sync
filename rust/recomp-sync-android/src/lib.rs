//! Núcleo de sync do Android em Rust via NDK — ponte JNI.
//!
//! A UI continua Kotlin e o Shizuku continua a ler/escrever os saves;
//! o Rust decide O QUÊ copiar (plano em `core.rs`, glob em `glob.rs`)
//! e expõe essa decisão ao Kotlin por JNI. Este crate não depende do
//! crate do PC: servidor, descoberta, capas e atualizador nem entram
//! na árvore de dependências do Android. Ver
//! `rust/android-ndk-core.md` para o desenho e o contrato JSON.
//!
//! Lado Kotlin (a criar na próxima rodada, em
//! `android/app/src/main/java/com/recompsavesync/sync/RustCore.kt`):
//! ```kotlin
//! package com.recompsavesync.sync
//!
//! object RustCore {
//!     init { System.loadLibrary("recompsavesync") }
//!
//!     @JvmStatic external fun planSync(
//!         localJson: String, remoteJson: String, includeJson: String,
//!     ): String?
//!
//!     @JvmStatic external fun planInitialSync(
//!         localJson: String, remoteJson: String, source: String,
//!         includeJson: String,
//!     ): String?
//!
//!     @JvmStatic external fun sha256Hex(data: ByteArray): String?
//!     @JvmStatic external fun globMatch(pattern: String, text: String): Boolean
//!     @JvmStatic external fun version(): String?
//! }
//! ```
//!
//! Erros (JSON inválido, JNI) devolvem `null` — o Kotlin trata `null`
//! como falha e regista-a no Registro, sem rebentar o app. Os testes
//! da lógica pura vivem em `plan.rs` e correm no host (`cargo test`);
//! as funções JNI em si só correm num aparelho/emulador Android.

mod core;
mod glob;
mod plan;

use crate::glob::glob_match;
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jboolean, jstring, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

/// Lê uma `java.lang.String` para Rust. `null` do Kotlin dá erro.
fn read_string(env: &mut JNIEnv, value: &JString) -> Result<String, jni::errors::Error> {
    Ok(env.get_string(value)?.into())
}

/// Devolve uma String ao Kotlin, ou `null` em caso de erro de JNI.
fn return_string(env: &JNIEnv, value: String) -> jstring {
    match env.new_string(value) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Plano de sync em JSON (ver `plan::plan_sync_json`).
///
/// `localJson`: manifesto local do Shizuku
/// (`[{"rel","size","mtime","sha256": null}]`); `remoteJson`: manifesto
/// do PC (`SyncClient.manifest`); `includeJson`: padrões do perfil
/// (`["*"]`). Devolve o plano em JSON ou `null` se o JSON for inválido.
#[no_mangle]
pub extern "system" fn Java_com_recompsavesync_sync_RustCore_planSync(
    mut env: JNIEnv,
    _class: JClass,
    local_json: JString,
    remote_json: JString,
    include_json: JString,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let local = read_string(&mut env, &local_json).map_err(|e| e.to_string())?;
        let remote = read_string(&mut env, &remote_json).map_err(|e| e.to_string())?;
        let include = read_string(&mut env, &include_json).map_err(|e| e.to_string())?;
        plan::plan_sync_json(&local, &remote, &include)
    })();
    match out {
        Ok(json) => return_string(&env, json),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Plano do sync inicial forçado (ver `plan::plan_initial_sync_json`).
///
/// `source`: `"android"` (envia tudo do celular) ou `"pc"` (recebe
/// tudo do PC). Devolve o plano em JSON ou `null` se o JSON ou a
/// origem forem inválidos.
#[no_mangle]
pub extern "system" fn Java_com_recompsavesync_sync_RustCore_planInitialSync(
    mut env: JNIEnv,
    _class: JClass,
    local_json: JString,
    remote_json: JString,
    source: JString,
    include_json: JString,
) -> jstring {
    let out = (|| -> Result<String, String> {
        let local = read_string(&mut env, &local_json).map_err(|e| e.to_string())?;
        let remote = read_string(&mut env, &remote_json).map_err(|e| e.to_string())?;
        let source = read_string(&mut env, &source).map_err(|e| e.to_string())?;
        let include = read_string(&mut env, &include_json).map_err(|e| e.to_string())?;
        plan::plan_initial_sync_json(&local, &remote, &source, &include)
    })();
    match out {
        Ok(json) => return_string(&env, json),
        Err(_) => std::ptr::null_mut(),
    }
}

/// SHA-256 hexadecimal de bytes (o Kotlin lê o arquivo via Shizuku).
/// Devolve `null` se o array for `null` ou a JNI falhar.
#[no_mangle]
pub extern "system" fn Java_com_recompsavesync_sync_RustCore_sha256Hex(
    env: JNIEnv,
    _class: JClass,
    data: JByteArray,
) -> jstring {
    let out = (|| -> Result<String, jni::errors::Error> {
        let bytes = env.convert_byte_array(&data)?;
        Ok(plan::sha256_hex(&bytes))
    })();
    match out {
        Ok(hex) => return_string(&env, hex),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Casa `text` com um padrão glob estilo `fnmatch` (`*`, `?`,
/// `[seq]`), com a mesma semântica do núcleo do PC e sem alocar no
/// casamento (padrão preparado, ver `glob.rs`). O Kotlin já tem o
/// seu (`SyncEngine.globMatch`); este existe para haver uma só
/// implementação quando o `SyncEngine` passar a chamar o Rust.
#[no_mangle]
pub extern "system" fn Java_com_recompsavesync_sync_RustCore_globMatch(
    mut env: JNIEnv,
    _class: JClass,
    pattern: JString,
    text: JString,
) -> jboolean {
    let matched = (|| -> Result<bool, jni::errors::Error> {
        let pattern = read_string(&mut env, &pattern)?;
        let text = read_string(&mut env, &text)?;
        Ok(glob_match(&pattern, &text))
    })();
    match matched {
        Ok(true) => JNI_TRUE,
        Ok(false) => JNI_FALSE,
        Err(_) => JNI_FALSE,
    }
}

/// Versão do núcleo (a do pacote deste crate).
#[no_mangle]
pub extern "system" fn Java_com_recompsavesync_sync_RustCore_version(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    return_string(&env, env!("CARGO_PKG_VERSION").to_string())
}
