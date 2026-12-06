package com.recompsavesync.sync

import com.recompsavesync.shizuku.ShizukuShell
import java.security.MessageDigest
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Motor de sync no Android — espelho de `windows/recomp_sync/sync_core.py`.
 *
 *  Regras: hash SHA-256 igual = nada a fazer; se diferir, vence o mais
 *  recente por mtime; antes de sobrescrever um arquivo local, backup
 *  da pasta inteira para Download/Recomp-Save-Sync-Backups/<jogo>/<timestamp>/.
 *  O servidor também guarda a versão antiga em `.versions/` no upload.
 */
class SyncEngine(
    private val game: GameProfile,
    private val client: SyncClient,
    private val log: (String) -> Unit = {},
) {
    companion object {
        const val BACKUP_ROOT = "/storage/emulated/0/Download/Recomp-Save-Sync-Backups"

        // Leveza (1.1.0): os padrões glob compilam-se uma vez e
        // reutilizam-se — antes cada arquivo testado contra cada
        // padrão voltava a construir (e compilar) o Regex do zero.
        private val globRegexCache = java.util.concurrent.ConcurrentHashMap<String, Regex>()
    }

    /** Qual lado tinha o save mais recente no último sync:
     *  "PC" | "Celular" | "ambos" | "iguais" (e quantos arquivos mudaram). */
    var lastDirection: String? = null
        private set
    var lastChanged: Int = 0
        private set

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

    /** Padrões glob do perfil: "*" = tudo; "*.sav" = só .sav, etc.
     *  O padrão é testado contra o caminho relativo e contra o nome do
     *  arquivo, para "subpasta/arquivo.sav" também funcionar. */
    private fun matches(rel: String, include: List<String>): Boolean {
        if (include.isEmpty()) return true
        return include.any { pat ->
            globMatch(pat, rel) || globMatch(pat, rel.substringAfterLast("/"))
        }
    }

    private fun globMatch(pattern: String, text: String): Boolean {
        val regex = globRegexCache.getOrPut(pattern) {
            val sb = StringBuilder("^")
            for (ch in pattern) {
                when (ch) {
                    '*' -> sb.append(".*")
                    '?' -> sb.append(".")
                    '.', '(', ')', '+', '|', '^', '$', '{', '}', '[', ']', '\\' ->
                        sb.append("\\").append(ch)
                    else -> sb.append(ch)
                }
            }
            sb.append("$")
            Regex(sb.toString())
        }
        return regex.matches(text)
    }

    private fun stamp(): String =
        SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(Date())

    /** Uma sincronização completa. Devolve um resumo em português. */
    fun sync(): String {
        val local = ShizukuShell.listFiles(game.androidSavePath)
            .filter { matches(it.first, game.include) }
            .associate { it.first to it } // nome -> (nome, tamanho, mtime)
        val remote = client.manifest(game.gameId)
            .filter { matches(it.rel, game.include) }
            .associateBy { it.rel }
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

        for (rel in (local.keys + remote.keys).sorted()) {
            val l = local[rel]
            val r = remote[rel]
            when {
                l != null && r != null -> {
                    // (1.0.1) Mesmo tamanho E mesmo mtime: o arquivo
                    // não mudou — não vale a pena ler o arquivo
                    // inteiro via Shizuku nem calcular o SHA-256. A
                    // comparação por mtime é a mesma que já decidia
                    // o vencedor abaixo.
                    if (l.second == r.size && l.third == r.mtime) continue
                    val data = ShizukuShell.readFileBase64("${game.androidSavePath}/$rel")
                        ?: continue
                    if (sha256(data) == r.sha256) continue // iguais
                    if (l.third > r.mtime) {
                        client.upload(game.gameId, rel, data)
                        sent++
                        changed += "enviado $rel (este celular mais recente)"
                    } else {
                        ensureBackup()
                        val bytes = client.download(game.gameId, rel)
                        ShizukuShell.writeFileBase64("${game.androidSavePath}/$rel", bytes)
                        received++
                        changed += "recebido $rel (PC mais recente)"
                    }
                }
                l != null -> {
                    val data = ShizukuShell.readFileBase64("${game.androidSavePath}/$rel") ?: continue
                    client.upload(game.gameId, rel, data)
                    sent++
                    changed += "enviado $rel (só existe aqui)"
                }
                r != null -> {
                    ensureBackup()
                    val bytes = client.download(game.gameId, rel)
                    ShizukuShell.writeFileBase64("${game.androidSavePath}/$rel", bytes)
                    received++
                    changed += "recebido $rel (só existe no PC)"
                }
            }
        }
        lastChanged = changed.size
        lastDirection = when {
            changed.isEmpty() -> "iguais"
            sent > 0 && received == 0 -> "Celular"
            received > 0 && sent == 0 -> "PC"
            else -> "ambos"
        }
        val summary = if (changed.isEmpty()) "Saves já iguais — nada a fazer."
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
     */
    fun syncForced(source: String): String {
        val changed = mutableListOf<String>()
        if (source == "android") {
            // Passo a passo no Registro: em 0.1.5 este método corria
            // sem deixar rasto — se o listFiles ou o upload
            // pendurasse, o Registro parava no "a enviar o save" e
            // ninguém sabia onde. Pasta vazia também era silêncio:
            // agora é erro explícito, sem marcar o sync como feito.
            log("a listar os saves em ${game.androidSavePath} (Shizuku)…")
            if (!ShizukuShell.folderExists(game.androidSavePath)) {
                throw java.io.IOException(
                    "Pasta não existe no celular: "
                    + "${game.androidSavePath} — confira o caminho "
                    + "do save nas configurações do jogo.")
            }
            val local = ShizukuShell.listFiles(game.androidSavePath)
                .filter { matches(it.first, game.include) }
            log("encontrados ${local.size} arquivo(s) no celular.")
            if (local.isEmpty()) {
                throw java.io.IOException(
                    "Nenhum save encontrado no celular em "
                    + "${game.androidSavePath} — o save está no PC? "
                    + "Escolha 'Começar pelo PC' ou jogue uma vez no "
                    + "celular primeiro.")
            }
            for ((rel, size, _) in local) {
                log("a enviar $rel ($size bytes) para o PC…")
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
                .filter { matches(it.rel, game.include) }
            log("o PC tem ${remote.size} arquivo(s) no store.")
            var backedUp = false
            for (r in remote) {
                if (!backedUp) {
                    ShizukuShell.backupFolder(game.androidSavePath, BACKUP_ROOT, game.gameId, stamp())
                    backedUp = true
                    log("backup local em $BACKUP_ROOT/${game.gameId}/")
                }
                val bytes = client.download(game.gameId, r.rel)
                ShizukuShell.writeFileBase64("${game.androidSavePath}/${r.rel}", bytes)
                changed += "recebido ${r.rel} (origem: PC)"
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
