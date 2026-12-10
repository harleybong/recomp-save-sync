package com.recompsavesync.sync

import android.content.ContentValues
import android.content.Context
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.util.Log
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Registro de erros que sobrevive ao fechar o app — e a crashes.
 *
 *  O LogStore antigo vivia só em memória: quando o app fechava com
 *  bug, o registro sumia junto e não havia como saber o que aconteceu.
 *  Aqui tudo é guardado em arquivo, em dois lugares:
 *    - interno: filesDir/app-log.txt e filesDir/crash-log.txt
 *    - externo: Android/data/com.recompsavesync/files/ (o mesmo, copiado) —
 *      este dá para abrir pelo PC via USB, sem root.
 *
 *  O handler global é instalado pela RecompApp (Application.onCreate),
 *  antes de qualquer Activity: um erro sem tratamento grava o stack
 *  trace completo no crash-log e só depois deixa o Android mostrar o
 *  diálogo de "app fechou". Na próxima abertura, a tela Registro
 *  mostra o último crash no topo.
 *
 *  0.1.2: o handler passa a ser instalado em attachBaseContext()
 *  (que corre ANTES dos ContentProviders) — um crash no
 *  ShizukuProvider, que corre antes do Application.onCreate(),
 *  também fica gravado. E cada crash também deixa uma cópia em
 *  Downloads (via MediaStore, sem permissão extra), porque a pasta
 *  Android/data/com.recompsavesync/files/ nem sempre aparece no PC via USB.
 *  O crash-log NÃO contém segredos: só nomes de jogos, o IP local
 *  do PC (192.168.x.x) e mensagens de erro — o token de sync nunca
 *  é escrito em log (verificado por grep em 2026-12-05).
 */
object CrashLog {
    private const val TAG = "RecompSaveSync"
    private const val LOG_FILE = "app-log.txt"
    private const val CRASH_FILE = "crash-log.txt"
    private const val MAX_LINES = 300

    // Leveza (1.1.0): o trim lia e reescrevia o arquivo inteiro a
    // CADA linha de log (O(n) por append). Agora só se verifica de
    // 25 em 25 appends — o teto de 300 linhas continua a valer, só
    // é aplicado em lotes.
    private var appendsSinceTrim = 0
    private const val TRIM_EVERY_APPENDS = 25

    @Volatile
    private var appContext: Context? = null

    @Volatile
    private var handlerInstalled = false

    fun init(context: Context) {
        appContext = context.applicationContext
    }

    /** Instala o handler global de erros sem tratamento (só uma vez —
     *  a RecompApp chama isto em attachBaseContext() E em onCreate()). */
    fun installUncaughtHandler() {
        if (handlerInstalled) return
        handlerInstalled = true
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, throwable ->
            try {
                writeCrash(throwable)
            } catch (_: Exception) {
            }
            try {
                Log.e(TAG, "Crash sem tratamento", throwable)
            } catch (_: Exception) {
            }
            previous?.uncaughtException(thread, throwable)
                ?: run {
                    // Sem handler anterior: não esconder o crash.
                    android.os.Process.killProcess(android.os.Process.myPid())
                    System.exit(10)
                }
        }
    }

    private fun files(ctx: Context): List<File> {
        val out = mutableListOf<File>()
        try {
            out += File(ctx.filesDir, LOG_FILE)
        } catch (_: Exception) {
        }
        try {
            ctx.getExternalFilesDir(null)?.let { out += File(it, LOG_FILE) }
        } catch (_: Exception) {
        }
        return out
    }

    private fun crashFiles(ctx: Context): List<File> {
        val out = mutableListOf<File>()
        try {
            out += File(ctx.filesDir, CRASH_FILE)
        } catch (_: Exception) {
        }
        try {
            ctx.getExternalFilesDir(null)?.let { out += File(it, CRASH_FILE) }
        } catch (_: Exception) {
        }
        return out
    }

    private fun stamp(): String =
        SimpleDateFormat("dd/MM HH:mm:ss", Locale.getDefault()).format(Date())

    /** Guarda uma linha no registro persistente (nunca lança exceção). */
    @Synchronized
    fun append(msg: String) {
        val ctx = appContext ?: return
        val line = "[${stamp()}] $msg"
        val files = files(ctx)
        for (f in files) {
            try {
                f.parentFile?.mkdirs()
                f.appendText(line + "\n")
            } catch (_: Exception) {
            }
        }
        if (++appendsSinceTrim >= TRIM_EVERY_APPENDS) {
            appendsSinceTrim = 0
            for (f in files) trim(f)
        }
    }

    private fun trim(file: File) {
        try {
            val lines = file.readLines()
            if (lines.size > MAX_LINES) {
                file.writeText(lines.takeLast(MAX_LINES).joinToString("\n") + "\n")
            }
        } catch (_: Exception) {
        }
    }

    /** Grava o crash completo (stack trace) no crash-log. */
    @Synchronized
    fun writeCrash(throwable: Throwable) {
        val ctx = appContext ?: return
        val header = "===== CRASH ${stamp()} =====\n" +
            "${throwable.javaClass.name}: ${throwable.message}\n"
        val trace = Log.getStackTraceString(throwable)
        val cause = generateSequence(throwable.cause) { it.cause }
            .joinToString("\n") { "Causado por: ${it.javaClass.name}: ${it.message}" }
        val text = header + trace +
            (if (cause.isNotBlank()) "\n$cause\n" else "") + "\n"
        for (f in crashFiles(ctx)) {
            try {
                f.parentFile?.mkdirs()
                f.appendText(text)
            } catch (_: Exception) {
            }
        }
        writeDownloadCopy(ctx, text)
        append("CRASH: ${throwable.javaClass.simpleName}: ${throwable.message}")
    }

    /** Cópia do crash em Downloads (via MediaStore, API 29+, sem
     *  permissão extra): a pasta Android/data/... nem sempre aparece
     *  no PC via USB. Nunca lança exceção. */
    private fun writeDownloadCopy(ctx: Context, text: String) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return
        try {
            val values = ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME,
                    "recomp-save-sync-crash-log.txt")
                put(MediaStore.Downloads.MIME_TYPE, "text/plain")
                put(MediaStore.Downloads.RELATIVE_PATH,
                    Environment.DIRECTORY_DOWNLOADS)
            }
            val uri = ctx.contentResolver.insert(
                MediaStore.Downloads.EXTERNAL_CONTENT_URI, values) ?: return
            ctx.contentResolver.openOutputStream(uri)?.use { out ->
                out.write(text.toByteArray())
            }
        } catch (_: Exception) {
        }
    }

    /** Último crash gravado, ou null se nunca houve. */
    fun lastCrash(): String? {
        val ctx = appContext ?: return null
        for (f in crashFiles(ctx)) {
            try {
                if (f.exists()) {
                    val text = f.readText().trim()
                    if (text.isNotBlank()) return text
                }
            } catch (_: Exception) {
            }
        }
        return null
    }

    /** Últimas linhas do registro persistente (para a tela Registro). */
    fun readLog(): String {
        val ctx = appContext ?: return ""
        for (f in files(ctx)) {
            try {
                if (f.exists()) return f.readText()
            } catch (_: Exception) {
            }
        }
        return ""
    }

    /** Apaga o crash já visto (depois de mostrar na tela Registro). */
    fun clearCrash() {
        val ctx = appContext ?: return
        for (f in crashFiles(ctx)) {
            try {
                if (f.exists()) f.delete()
            } catch (_: Exception) {
            }
        }
    }

    /** Apaga o registro persistente (app-log.txt) — o que a tela
     *  Registro mostra. Sem isto, o botão de apagar só limpava o
     *  crash-log e o registro continuava na tela. */
    fun clearLog() {
        val ctx = appContext ?: return
        for (f in files(ctx)) {
            try {
                if (f.exists()) f.delete()
            } catch (_: Exception) {
            }
        }
    }
}
