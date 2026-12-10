package com.recompsavesync.sync

/** Ponte JNI para o núcleo Rust (`rust/recomp-sync-android`, lib `recompsavesync`).
 *
 *  O Rust decide O QUÊ copiar (`plan_sync_lazy` / plano inicial); o
 *  Kotlin continua com o Shizuku, o HTTP e a UI. Os nomes e as
 *  assinaturas aqui têm de bater exatamente com as funções
 *  `Java_com_recompsavesync_sync_RustCore_*` de
 *  `rust/recomp-sync-android/src/lib.rs` — ver
 *  `rust/android-ndk-core.md` §2 para o contrato JSON.
 *
 *  Erros da ponte devolvem `null` (nunca lançam exceção para o
 *  Kotlin): JSON inválido, JNI, ou a biblioteca por carregar. O
 *  `SyncEngine` trata `null` como falha e regista-a no Registro.
 */
object RustCore {
    /** true quando a biblioteca nativa carregou. Se o `.so` não
     *  estiver no APK (ex.: build sem a tarefa do cargo-ndk no
     *  Gradle), fica false e nenhuma chamada nativa é tentada. */
    var available: Boolean = false
        private set

    init {
        available = try {
            System.loadLibrary("recompsavesync")
            true
        } catch (_: Throwable) {
            false
        }
    }

    /** Plano de sync em JSON (ver `plan::plan_sync_json` no Rust).
     *
     *  `localJson`: manifesto local do Shizuku, sem hash:
     *  `[{"rel", "size", "mtime", "sha256": null}]`. `remoteJson`:
     *  manifesto do PC, com `sha256`. `includeJson`: padrões do
     *  perfil, ex.: `["*"]`. Devolve o plano em JSON
     *  (`{"actions": [{"rel", "direction": "push"|"pull", "reason"}],
     *  "need_hash": [...], "skipped_equal": n}`) ou `null` se o JSON
     *  for inválido ou a ponte falhar. */
    @JvmStatic external fun planSync(
        localJson: String, remoteJson: String, includeJson: String,
    ): String?

    /** Plano do sync inicial forçado (ver `plan::plan_initial_sync_json`).
     *
     *  `source`: `"android"` (envia tudo do celular) ou `"pc"`
     *  (recebe tudo do PC). Mesmo formato JSON do `planSync` (sem
     *  `need_hash`). Devolve `null` se o JSON ou a origem forem
     *  inválidos ou a ponte falhar. */
    @JvmStatic external fun planInitialSync(
        localJson: String, remoteJson: String, source: String,
        includeJson: String,
    ): String?

    /** SHA-256 hexadecimal de bytes (o Kotlin lê o arquivo via Shizuku
     *  e passa os bytes). Devolve `null` se a ponte falhar. */
    @JvmStatic external fun sha256Hex(data: ByteArray): String?

    /** Casa `text` com um padrão glob estilo `fnmatch` (`*`, `?`,
     *  `[seq]`), o mesmo `matches_include` do núcleo Windows. */
    @JvmStatic external fun globMatch(pattern: String, text: String): Boolean

    /** Versão do núcleo (2.0.0 — a do pacote `recomp-sync`). */
    @JvmStatic external fun version(): String?
}
