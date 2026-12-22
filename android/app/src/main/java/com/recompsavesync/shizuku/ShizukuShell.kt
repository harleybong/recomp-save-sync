package com.recompsavesync.shizuku

import android.content.ComponentName
import android.content.ServiceConnection
import android.content.pm.PackageManager
import android.os.IBinder
import android.os.Looper
import com.recompsavesync.shell.IShellService
import com.recompsavesync.R
import com.recompsavesync.shell.ShellUserService
import com.recompsavesync.sync.AppStrings
import rikka.shizuku.Shizuku
import java.io.IOException

/** Comandos shell com privilégio de ADB (uid shell) via Shizuku UserService.
 *
 *  É isto que permite ler/escrever
 *  `/storage/emulated/0/Android/data/org.wwhdrecomp.app/...` no
 *  Android 13+, onde um app normal (e o SAF) é bloqueado.
 *  Sem root: o usuário instala o app Shizuku uma vez, liga a
 *  depuração sem fios e concede a permissão a este app.
 *
 *  Implementação: o `Shizuku.newProcess` está privado/deprecado na API
 *  13.1.5 (removido na API 14), por isso usamos o caminho oficial —
 *  um UserService (`ShellUserService`), que corre noutro processo como
 *  shell e executa `sh -c <comando>` via Binder. Ver README do Shizuku:
 *  "UserService" (a classe do serviço estende o Stub do AIDL).
 */
object ShizukuShell {

    data class Result(val exitCode: Int, val stdout: ByteArray, val stderr: String)

    fun isRunning(): Boolean = try {
        Shizuku.pingBinder()
    } catch (_: Exception) {
        false
    }

    /**
     * CUIDADO: `Shizuku.checkSelfPermission()` lança
     * IllegalStateException ("binder haven't been received") quando o
     * Shizuku ainda não entregou o binder a este app, e
     * RuntimeException quando a chamada IPC falha (Shizuku morreu no
     * meio). Por isso NUNCA se chama o método direto sem try/catch —
     * foi um dos candidatos ao crash ao abrir o app (a tela principal
     * consultava isto no onResume, antes de qualquer UI aparecer).
     * Sem binder ou sem resposta = sem permissão, sem crash.
     */
    fun hasPermission(): Boolean = try {
        Shizuku.checkSelfPermission() == PackageManager.PERMISSION_GRANTED
    } catch (_: Exception) {
        false
    }

    /** Pede a permissão ao Shizuku. Devolve false se nem deu para pedir. */
    fun requestPermission(requestCode: Int): Boolean = try {
        Shizuku.requestPermission(requestCode)
        true
    } catch (_: Exception) {
        false
    }

    /** Logger opcional (MainActivity / GameMonitorService ligam-no
     *  ao LogStore): o bind e o exec do Shizuku eram uma caixa
     *  preta — se o UserService nunca ligasse, o sync ficava
     *  pendurado sem uma linha no Registro. Agora cada passo do
     *  bind deixa rasto. */
    var logger: ((String) -> Unit)? = null
    private fun log(msg: String) {
        try {
            logger?.invoke(msg)
        } catch (_: Exception) {
        }
    }

    // -- UserService ------------------------------------------------------
    private val lock = Object()
    private var service: IShellService? = null
    private var binding = false
    /** Quando o bind atual começou: se o onServiceConnected nunca
     *  chegar, o bind fica "preso" em true para sempre e nenhum
     *  getService() posterior volta a tentar — foi um dos candidatos
     *  ao sync pendurado. Passados 20 s, o bind é dado como
     *  falhado e a próxima chamada tenta de novo. */
    private var bindStartedMs = 0L

    private val connection = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName?, binder: IBinder?) {
            synchronized(lock) {
                service = IShellService.Stub.asInterface(binder)
                binding = false
                lock.notifyAll()
            }
            log("Shizuku: serviço de shell ligado.")
        }

        override fun onServiceDisconnected(name: ComponentName?) {
            synchronized(lock) {
                service = null
                binding = false
                lock.notifyAll()
            }
            log("Shizuku: serviço de shell desligado.")
        }
    }

    private fun userServiceArgs() =
        Shizuku.UserServiceArgs(
            ComponentName("com.recompsavesync", ShellUserService::class.java.name),
        )
            .daemon(false)
            .processNameSuffix("shell")
            .tag("shell")
            .version(1)

    /** Liga ao serviço em segundo plano (chamar ao abrir o app/serviço).
     *  Nunca lança exceção: se o Shizuku não estiver rodando, sem
     *  permissão, ou o binder morrer no meio, simplesmente não liga —
     *  o app abre do mesmo jeito e mostra "Shizuku não está rodando". */
    fun bindAsync() {
        try {
            synchronized(lock) {
                if (service != null || binding) return
                if (!isRunning() || !hasPermission()) {
                    log("Shizuku: sem ligar (rodando=${isRunning()} "
                        + "permissão=${hasPermission()}).")
                    return
                }
                binding = true
                bindStartedMs = System.currentTimeMillis()
                try {
                    Shizuku.bindUserService(userServiceArgs(), connection)
                    log("Shizuku: a ligar o serviço de shell…")
                } catch (e: Exception) {
                    binding = false
                    log("Shizuku: falha ao pedir o bind: ${e.message}")
                }
            }
        } catch (_: Exception) {
        }
    }

    /** Termina o processo do serviço (best-effort). */
    fun shutdown() {
        synchronized(lock) {
            try {
                service?.destroy()
            } catch (_: Exception) {
            }
            service = null
        }
    }

    private fun getService(): IShellService {
        synchronized(lock) {
            service?.let { return it }
            if (!isRunning() || !hasPermission()) {
                throw IOException(AppStrings.get(R.string.shizuku_not_active))
            }
            // Na thread principal não se pode esperar pelo bind (o
            // onServiceConnected também corre nela) — quem chama tenta
            // de novo no próximo poll.
            if (Looper.myLooper() == Looper.getMainLooper()) {
                bindAsync()
                throw IOException(AppStrings.get(R.string.shizuku_starting_retry))
            }
            // Bind preso: o pedido foi feito há mais de 20 s e o
            // onServiceConnected nunca chegou (o processo do
            // UserService pode ter morrido ao arrancar). Sem isto,
            // todas as chamadas seguintes esperavam 15 s e falhavam
            // sempre, sem nunca tentar ligar de novo.
            if (binding && System.currentTimeMillis() - bindStartedMs > 20_000) {
                log("Shizuku: bind preso há mais de 20 s — a tentar de novo.")
                binding = false
            }
            if (!binding) {
                binding = true
                bindStartedMs = System.currentTimeMillis()
                try {
                    Shizuku.bindUserService(userServiceArgs(), connection)
                    log("Shizuku: a ligar o serviço de shell…")
                } catch (e: Exception) {
                    binding = false
                    throw IOException(AppStrings.get(R.string.shizuku_bind_failed, e.message ?: ""), e)
                }
            }
            val deadline = System.currentTimeMillis() + 15_000
            while (service == null && System.currentTimeMillis() < deadline) {
                lock.wait(1000)
            }
            return service ?: throw IOException(
                AppStrings.get(R.string.shizuku_bind_timeout))
        }
    }

    /** Corre `sh -c <command>` como shell (uid 2000) e devolve stdout. */
    fun run(command: String): Result {
        val svc = getService()
        val out = try {
            svc.exec(command)
        } catch (e: Exception) {
            synchronized(lock) { service = null }
            throw IOException(AppStrings.get(R.string.shizuku_command_failed, e.message ?: ""), e)
        }
        val nl = out.indexOf('\n')
        val exit = if (nl >= 0) out.substring(0, nl).toIntOrNull() ?: -1 else -1
        val stdout = if (nl >= 0) out.substring(nl + 1) else ""
        return Result(exit, stdout.toByteArray(), "")
    }

    fun shellQuote(path: String): String = "'" + path.replace("'", "'\\''") + "'"

    /** A pasta existe? (teste separado do listFiles: um `stat` numa
     *  pasta inexistente falha com o mesmo exit != 0 de uma pasta
     *  vazia — e foi assim que o caminho errado
     *  ".../files/data/save/user" passou por "Pasta OK: 0
     *  arquivo(s)" em vez de "pasta não existe".) */
    fun folderExists(dir: String): Boolean {
        val r = run("test -d ${shellQuote(dir)} && echo yes || echo no")
        return r.exitCode == 0 &&
            r.stdout.decodeToString().trim() == "yes"
    }

    /** `stat` de cada arquivo da pasta: "tamanho|mtime|nome" por linha.
     *  Pasta inexistente ou sem acesso -> lista vazia (o chamador que
     *  precisa de distinguir usa folderExists() antes). */
    fun listFiles(dir: String): List<Triple<String, Long, Long>> {
        val r = run("stat -c '%s|%Y|%n' ${shellQuote(dir)}/* 2>/dev/null")
        if (r.exitCode != 0) return emptyList()
        return r.stdout.decodeToString().lines()
            .filter { it.isNotBlank() }
            .mapNotNull { line ->
                val parts = line.split("|")
                if (parts.size < 3) null
                else Triple(parts[2].substringAfterLast("/"), parts[0].toLong(), parts[1].toLong())
            }
    }

    /** Lê um arquivo binário via base64 (evita problemas de bytes no shell). */
    fun readFileBase64(path: String): ByteArray? {
        val r = run("base64 -w0 ${shellQuote(path)}")
        if (r.exitCode != 0) return null
        return try {
            android.util.Base64.decode(r.stdout.decodeToString().trim(), android.util.Base64.DEFAULT)
        } catch (_: IllegalArgumentException) {
            null
        }
    }

    /** Escreve bytes num arquivo (cria as pastas). Usa arquivo temporário + rename. */
    fun writeFileBase64(path: String, data: ByteArray): Boolean {
        val b64 = android.util.Base64.encodeToString(data, android.util.Base64.NO_WRAP)
        val dir = path.substringBeforeLast("/")
        // Blocos de 64 KiB de base64 (otimizacao 13): bem abaixo do
        // limite de transacao do Binder e do tamanho de comando.
        val tmp = "$path.tmp"
        var ok = run("mkdir -p ${shellQuote(dir)} && : > ${shellQuote(tmp)}").exitCode == 0
        b64.chunked(65536).forEach { chunk ->
            if (run("printf '%s' '$chunk' >> ${shellQuote(tmp)}").exitCode != 0) ok = false
        }
        if (!ok) return false
        val r = run(
            "base64 -d ${shellQuote(tmp)} > ${shellQuote(path)}" +
                " && rm ${shellQuote(tmp)}" +
                " && chmod 666 ${shellQuote(path)}",
        )
        return r.exitCode == 0
    }

    /** Copia a pasta inteira do save para um backup com timestamp. */
    fun backupFolder(srcDir: String, backupRoot: String, gameId: String, stamp: String): Boolean {
        val dest = "$backupRoot/$gameId/$stamp"
        val r = run(
            "mkdir -p ${shellQuote(dest)}" +
                " && cp -a ${shellQuote(srcDir)}/. ${shellQuote(dest)}/",
        )
        return r.exitCode == 0
    }

    /** Nomes das subpastas de `dir` (para listar os backups de um jogo). */
    fun listDirs(dir: String): List<String> {
        val r = run("ls -1 ${shellQuote(dir)} 2>/dev/null")
        if (r.exitCode != 0) return emptyList()
        return r.stdout.decodeToString().lines().filter { it.isNotBlank() }
    }

    /** Copia o conteúdo de uma pasta para outra (usado no restaurar). */
    fun copyFolder(srcDir: String, destDir: String): Boolean {
        val r = run(
            "mkdir -p ${shellQuote(destDir)}" +
                " && cp -a ${shellQuote(srcDir)}/. ${shellQuote(destDir)}/",
        )
        return r.exitCode == 0
    }

    /** Quantos arquivos há numa pasta (recursivo). */
    fun countFiles(dir: String): Int {
        val r = run("find ${shellQuote(dir)} -type f 2>/dev/null | wc -l")
        if (r.exitCode != 0) return 0
        return r.stdout.decodeToString().trim().toIntOrNull() ?: 0
    }

    /** SHA-256 no shell (otimizacao 12): o arquivo nao atravessa o
     *  Binder em base64. Sem sha256sum ou saida ilegivel, null e o
     *  chamador cai na leitura atual. */
    fun sha256File(path: String): String? {
        val r = try {
            run("sha256sum ${shellQuote(path)} 2>/dev/null")
        } catch (_: Exception) {
            return null
        }
        if (r.exitCode != 0) return null
        return parseSha256Sum(r.stdout.decodeToString())
    }

    fun parseSha256Sum(output: String): String? {
        val hash = output.trim().split(Regex("\\s+")).firstOrNull() ?: return null
        return hash.takeIf { it.length == 64 && it.all { c -> c in '0'..'9' || c in 'a'..'f' } }
    }

    /** stat de varias pastas num comando so (otimizacao 14). */
    fun listFilesBatch(dirs: List<String>): Map<String, List<Triple<String, Long, Long>>> {
        if (dirs.isEmpty()) return emptyMap()
        if (dirs.size == 1) return mapOf(dirs[0] to listFiles(dirs[0]))
        val cmd = dirs.mapIndexed { i, dir ->
            "echo '@@DIR$i@@'; stat -c '%s|%Y|%n' ${shellQuote(dir)}/* 2>/dev/null"
        }.joinToString("; ") + "; true"
        val r = run(cmd)
        return parseStatBatch(r.stdout.decodeToString(), dirs)
    }

    fun parseStatBatch(
        output: String, dirs: List<String>,
    ): Map<String, List<Triple<String, Long, Long>>> {
        val result = dirs.associateWith { mutableListOf<Triple<String, Long, Long>>() }
        var current: MutableList<Triple<String, Long, Long>>? = null
        for (line in output.lines()) {
            val marker = Regex("@@DIR(\\d+)@@").matchEntire(line.trim())
            if (marker != null) {
                current = result[dirs.getOrNull(marker.groupValues[1].toInt())]
                continue
            }
            if (line.isBlank()) continue
            val parts = line.split("|")
            if (parts.size >= 3) {
                val size = parts[0].toLongOrNull()
                val mtime = parts[1].toLongOrNull()
                if (size != null && mtime != null) {
                    current?.add(Triple(parts[2].substringAfterLast("/"), size, mtime))
                }
            }
        }
        return result
    }

    /** Contagem de arquivos de varias pastas num comando so. */
    fun countFilesBatch(dirs: List<String>): Map<String, Int> {
        if (dirs.isEmpty()) return emptyMap()
        val cmd = dirs.mapIndexed { i, dir ->
            "echo '@@DIR$i@@'; find ${shellQuote(dir)} -type f 2>/dev/null | wc -l"
        }.joinToString("; ") + "; true"
        val r = run(cmd)
        return parseCountBatch(r.stdout.decodeToString(), dirs)
    }

    fun parseCountBatch(output: String, dirs: List<String>): Map<String, Int> {
        val result = dirs.associateWith { 0 }.toMutableMap()
        var current: String? = null
        for (line in output.lines()) {
            val marker = Regex("@@DIR(\\d+)@@").matchEntire(line.trim())
            if (marker != null) {
                current = dirs.getOrNull(marker.groupValues[1].toInt())
                continue
            }
            val n = line.trim().toIntOrNull()
            if (n != null && current != null) result[current] = n
        }
        return result
    }
}
