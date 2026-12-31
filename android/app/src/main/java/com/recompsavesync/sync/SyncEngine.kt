package com.recompsavesync.sync

import com.recompsavesync.R
import com.recompsavesync.shizuku.ShizukuShell
import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.security.MessageDigest
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Motor de sync no Android - decisão no Rust (`RustCore`), execução aqui.
 *
 *  Regras (as do `plan_sync_lazy` do Rust, iguais às da 1.1.11):
 *  hash SHA-256 igual = nada a fazer; se diferir, vence o mais
 *  recente por mtime; antes de sobrescrever um arquivo local, backup
 *  da pasta inteira para Download/Recomp-Save-Sync-Backups/<jogo>/<timestamp>/.
 *  O servidor também guarda a versão antiga em `.versions/` no upload.
 *
 *  A decisão (o quê copiar) vive no Rust para haver uma só
 *  implementação, partilhada com o Windows; a execução (ler/enviar/
 *  receber/escrever) continua aqui, porque precisa do Shizuku e do
 *  `SyncClient`. A otimização 1.0.1 mantém-se: mesmo tamanho E mesmo
 *  mtime = igual sem ler o arquivo - o plano vem em duas fases e só
 *  os arquivos em `need_hash` são lidos para calcular o hash.
 */
class SyncEngine(
    private val game: GameProfile,
    private val client: SyncClient,
    private val lastSyncEpoch: Long = 0L,
    private val log: (String) -> Unit = {},
) {
    data class PreviewItem(
        val rel: String,
        val direction: String,
        val localSize: Long?,
        val remoteSize: Long?,
        val localMtime: Long?,
        val remoteMtime: Long?,
        val conflict: Boolean,
    )
    data class Preview(val items: List<PreviewItem>, val equal: Int) {
        val hasConflicts: Boolean get() = items.any { it.conflict }
    }
    class ConflictException(val preview: Preview) : IOException("conflict")

    companion object {
        const val BACKUP_ROOT = "/storage/emulated/0/Download/Recomp-Save-Sync-Backups"
    }

    /** Qual lado tinha o save mais recente no último sync:
     *  "PC" | "Celular" | "ambos" | "iguais" (e quantos arquivos mudaram). */
    var lastDirection: String? = null
        private set
    var lastChanged: Int = 0
        private set

    /** Uma ação do plano do Rust. `direction`: "push" = o celular
     *  envia para o PC; "pull" = o celular recebe do PC. */
    private data class PlanAction(val rel: String, val direction: String)

    /** Plano do Rust: ações + arquivos cujo hash local ainda falta. */
    private data class SyncPlan(val actions: List<PlanAction>, val needHash: List<String>, val equal: Int = 0)

    // Leveza (1.1.0): "%02x".format() por byte criava um Formatter
    // por byte do hash; a tabela hex faz o mesmo resultado.
    private fun sha256(data: ByteArray): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(data)
        val hex = CharArray(digest.size * 2)
        val digits = "0123456789abcdef"
        for (i in digest.indices) {
            val b = digest[i].toInt() and 0xFF
            hex[i * 2] = digits[b ushr 4]
            hex[i * 2 + 1] = digits[b and 0x0F]
        }
        return hex.concatToString()
    }

    private fun stamp(): String =
        SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(Date())

    /** Manifesto local em JSON para o Rust:
     *  `[{"rel", "size", "mtime", "sha256": null}]`. `hashes` só
     *  preenche os arquivos da segunda fase; o resto vai `null` —
     *  é o Rust que decide se o hash faz falta (`need_hash`). */
    private fun localManifestJson(
        files: List<Triple<String, Long, Long>>,
        hashes: Map<String, String> = emptyMap(),
    ): String {
        val arr = JSONArray()
        for ((rel, size, mtime) in files) {
            arr.put(JSONObject().apply {
                put("rel", rel)
                put("size", size)
                put("mtime", mtime)
                val sha = hashes[rel]
                if (sha != null) put("sha256", sha) else put("sha256", JSONObject.NULL)
            })
        }
        return arr.toString()
    }

    /** Manifesto do PC em JSON para o Rust (o `sha256` vem sempre). */
    private fun remoteManifestJson(files: List<RemoteFile>): String {
        val arr = JSONArray()
        for (f in files) {
            arr.put(JSONObject().apply {
                put("rel", f.rel)
                put("size", f.size)
                put("mtime", f.mtime)
                put("sha256", f.sha256)
            })
        }
        return arr.toString()
    }

    private fun includeJson(): String = JSONArray(game.include).toString()

    /** Lê o plano do Rust (`null` = falha na ponte ou JSON inválido). */
    private fun parsePlan(json: String?): SyncPlan? {
        if (json == null) return null
        return try {
            val o = JSONObject(json)
            val actions = o.getJSONArray("actions")
            val list = (0 until actions.length()).map { i ->
                val a = actions.getJSONObject(i)
                PlanAction(a.getString("rel"), a.getString("direction"))
            }
            val need = o.optJSONArray("need_hash")
            val needHash = if (need == null) emptyList()
            else (0 until need.length()).map { need.getString(it) }
            SyncPlan(list, needHash, o.optInt("skipped_equal", 0))
        } catch (_: Exception) {
            null
        }
    }

    /** Hash SHA-256 de um arquivo local (lido via Shizuku); `null`
     *  se não der para ler. Usado só na segunda fase do plano. */
    private fun sha256Of(rel: String): String? {
        // Otimizacao 12: hash no shell; fallback leitura atual.
        ShizukuShell.sha256File("${game.androidSavePath}/$rel")?.let { return it }
        val data = ShizukuShell.readFileBase64("${game.androidSavePath}/$rel") ?: return null
        return sha256(data)
    }

    /** Falha da ponte: regista no Registro e LANÇA `IOException`.
     *  Os chamadores (`GameMonitorService`, `DailySyncWorker`,
     *  `DiscoveryWorker`, `MainActivity`) apanham a exceção e marcam
     *  erro - sem isto o `sync()` devolvia a mensagem de falha e os
     *  chamadores registavam "sincronizado" com o `lastDirection`
     *  antigo. */
    private fun planFailed(): Nothing {
        val msg = AppStrings.get(R.string.sync_engine_plan_failed)
        log(msg)
        throw IOException(msg)
    }

    /** Chama o plano do Rust sem deixar a falha rebentar o app
     *  (a biblioteca pode nem ter carregado - ver
     *  `RustCore.available`). */
    private fun rustPlanSync(
        localJson: String,
        remoteJson: String,
    ): SyncPlan? {
        if (!RustCore.available) return null
        val json = try {
            RustCore.planSync(localJson, remoteJson, includeJson())
        } catch (_: Throwable) {
            null
        }
        return parsePlan(json)
    }

    private fun rustPlanInitialSync(
        localJson: String,
        remoteJson: String,
        source: String,
    ): SyncPlan? {
        if (!RustCore.available) return null
        val json = try {
            RustCore.planInitialSync(localJson, remoteJson, source, includeJson())
        } catch (_: Throwable) {
            null
        }
        return parsePlan(json)
    }


    private fun computePlan(): Triple<List<Triple<String, Long, Long>>, List<RemoteFile>, SyncPlan> {
        val local = ShizukuShell.listFiles(game.androidSavePath)
        val remote = client.manifest(game.gameId)
        var plan = rustPlanSync(localManifestJson(local), remoteManifestJson(remote)) ?: planFailed()
        if (plan.needHash.isNotEmpty()) {
            val hashes = plan.needHash.mapNotNull { rel -> sha256Of(rel)?.let { rel to it } }.toMap()
            val missing = plan.needHash - hashes.keys
            if (missing.isNotEmpty()) {
                log("sem hash (não deu para ler via Shizuku): " + missing.joinToString(", ") + " - fica para o próximo sync.")
            }
            plan = rustPlanSync(localManifestJson(local, hashes), remoteManifestJson(remote)) ?: planFailed()
        }
        return Triple(local, remote, plan)
    }

    fun preview(): Preview {
        if (!RustCore.available) planFailed()
        val (local, remote, plan) = computePlan()
        return previewFrom(local, remote, plan)
    }

    private fun previewFrom(
        local: List<Triple<String, Long, Long>>,
        remote: List<RemoteFile>,
        plan: SyncPlan,
    ): Preview {
        val localByRel = local.associateBy { it.first }
        val remoteByRel = remote.associateBy { it.rel }
        val items = plan.actions.map { action ->
            val a = localByRel[action.rel]
            val b = remoteByRel[action.rel]
            PreviewItem(
                rel = action.rel,
                direction = action.direction,
                localSize = a?.second,
                remoteSize = b?.size,
                localMtime = a?.third,
                remoteMtime = b?.mtime,
                conflict = lastSyncEpoch > 0 && a != null && b != null &&
                    a.third > lastSyncEpoch && b.mtime > lastSyncEpoch,
            )
        }
        return Preview(items, plan.equal)
    }

    fun sync(): String {
        if (!RustCore.available) {
            val msg = AppStrings.get(R.string.sync_engine_rust_unavailable)
            log(msg)
            throw IOException(msg)
        }
        val (local, remote, plan) = computePlan()
        val preview = previewFrom(local, remote, plan)
        if (preview.hasConflicts) {
            log("CONFLITO: celular e PC mudaram desde o ultimo sync. Nada foi sobrescrito; escolha o lado na previa.")
            throw ConflictException(preview)
        }
        var backedUp = false
        val changed = mutableListOf<String>()
        var sent = 0 // arquivos enviados (este celular mais recente)
        var received = 0 // arquivos recebidos (PC mais recente)

        fun ensureBackup() {
            if (!backedUp) {
                ShizukuShell.backupFolder(game.androidSavePath, BACKUP_ROOT, game.gameId, stamp())
                backedUp = true
                log("backup local em $BACKUP_ROOT/${game.gameId}/")
            }
        }

        val localRels = local.map { it.first }.toSet()
        val remoteRels = remote.map { it.rel }.toSet()
        for (action in plan.actions) {
            val rel = action.rel
            if (action.direction == "push") {
                val data = ShizukuShell.readFileBase64("${game.androidSavePath}/$rel")
                    ?: continue
                client.upload(game.gameId, rel, data)
                sent++
                changed += if (rel !in remoteRels) "enviado $rel (só existe aqui)"
                else "enviado $rel (este celular mais recente)"
            } else {
                ensureBackup()
                val bytes = client.download(game.gameId, rel)
                ShizukuShell.writeFileBase64("${game.androidSavePath}/$rel", bytes)
                received++
                changed += if (rel !in localRels) "recebido $rel (só existe no PC)"
                else "recebido $rel (PC mais recente)"
            }
        }
        lastChanged = changed.size
        lastDirection = when {
            changed.isEmpty() -> "iguais"
            sent > 0 && received == 0 -> "Celular"
            received > 0 && sent == 0 -> "PC"
            else -> "ambos"
        }
        val summary = if (changed.isEmpty()) "Saves já iguais - nada a fazer."
        else changed.joinToString("\n")
        log(summary)
        return summary
    }

    /** Sync inicial forçado, na direção escolhida (sem olhar ao mtime).
     *
     *  - source "android": envia TODOS os arquivos do celular para o
     *    store (o servidor guarda a versão antiga em `.versions/`).
     *  - source "pc": recebe TODOS os arquivos do store, com backup
     *    do save do celular primeiro (o save substituído fica guardado).
     *  Depois disto os syncs voltam à regra normal (mtime vence).
     *
     *  Lança `IOException` se o núcleo Rust falhar - sem isto o
     *  sync inicial falhado era marcado como concluído.
     *
     *  O plano vem do Rust (`planInitialSync`); a execução é a mesma
     *  de sempre. O lado que não é a origem vai como lista vazia —
     *  o plano inicial só usa o lado da origem, e isto evita uma
     *  chamada que o código antigo nunca fazia (pedir o manifesto ao
     *  PC no ramo "android", listar os arquivos no ramo "pc").
     */
    fun syncForced(source: String): String {
        if (!RustCore.available) {
            val msg = AppStrings.get(R.string.sync_engine_rust_unavailable)
            log(msg)
            throw IOException(msg)
        }
        val changed = mutableListOf<String>()
        if (source == "android") {
            // Passo a passo no Registro: em 0.1.5 este método corria
            // sem deixar rasto - se o listFiles ou o upload
            // pendurasse, o Registro parava no "a enviar o save" e
            // ninguém sabia onde. Pasta vazia também era silêncio:
            // agora é erro explícito, sem marcar o sync como feito.
            log("a listar os saves em ${game.androidSavePath} (Shizuku)…")
            if (!ShizukuShell.folderExists(game.androidSavePath)) {
                throw java.io.IOException(AppStrings.get(
                    R.string.sync_engine_folder_missing, game.androidSavePath))
            }
            val local = ShizukuShell.listFiles(game.androidSavePath)
            val plan = rustPlanInitialSync(localManifestJson(local), "[]", "android")
                ?: planFailed()
            log("encontrados ${plan.actions.size} arquivo(s) no celular.")
            if (plan.actions.isEmpty()) {
                throw java.io.IOException(AppStrings.get(
                    R.string.sync_engine_no_save_phone, game.androidSavePath))
            }
            val sizes = local.associate { it.first to it.second }
            for (action in plan.actions) {
                val rel = action.rel
                log("a enviar $rel (${sizes[rel] ?: 0} bytes) para o PC…")
                val data = ShizukuShell.readFileBase64("${game.androidSavePath}/$rel")
                    ?: continue
                client.upload(game.gameId, rel, data)
                log("enviado $rel (${data.size} bytes).")
                changed += "enviado $rel (origem: este celular)"
            }
            lastDirection = "Celular"
        } else {
            log("a pedir a lista de arquivos ao PC…")
            val remote = client.manifest(game.gameId)
            val plan = rustPlanInitialSync("[]", remoteManifestJson(remote), "pc")
                ?: planFailed()
            log("o PC tem ${plan.actions.size} arquivo(s) no store.")
            var backedUp = false
            for (action in plan.actions) {
                if (!backedUp) {
                    ShizukuShell.backupFolder(game.androidSavePath, BACKUP_ROOT, game.gameId, stamp())
                    backedUp = true
                    log("backup local em $BACKUP_ROOT/${game.gameId}/")
                }
                val bytes = client.download(game.gameId, action.rel)
                ShizukuShell.writeFileBase64("${game.androidSavePath}/${action.rel}", bytes)
                changed += "recebido ${action.rel} (origem: PC)"
            }
            lastDirection = "PC"
        }
        lastChanged = changed.size
        val summary = if (changed.isEmpty()) "Nada para copiar no primeiro sync."
        else changed.joinToString("\n")
        log(summary)
        return summary
    }

    /** Restaura um backup (pasta com timestamp) para a pasta do save.
     *  Antes, faz backup do save atual. Devolve os arquivos restaurados. */
    fun restoreBackup(backupStamp: String): Int {
        val backupDir = "$BACKUP_ROOT/${game.gameId}/$backupStamp"
        ShizukuShell.backupFolder(game.androidSavePath, BACKUP_ROOT, game.gameId, stamp())
        val ok = ShizukuShell.copyFolder(backupDir, game.androidSavePath)
        if (!ok) return 0
        return ShizukuShell.countFiles(backupDir)
    }
}
