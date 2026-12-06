package com.recompsavesync.sync

import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Registro simples das últimas ações (máx. 200 linhas em memória).
 *  A tela principal NÃO mostra log técnico — ele vive na tela
 *  "Registro" (LogActivity).
 *
 *  Desde a 0.1.1, cada linha também é guardada em arquivo pelo
 *  CrashLog — antes o registro era só em memória e sumia quando o
 *  app fechava com bug, sem deixar como saber o que aconteceu. */
object LogStore {
    private val entries = mutableListOf<String>()

    // Leveza (1.1.0): um só SimpleDateFormat reutilizado — antes
    // criava-se um por linha de log. Seguro aqui: log() é
    // @Synchronized, por isso o formato nunca é usado em paralelo.
    private val timeFormat = SimpleDateFormat("HH:mm:ss", Locale.getDefault())

    @Synchronized
    fun log(msg: String) {
        val now = timeFormat.format(Date())
        entries.add("[$now] $msg")
        while (entries.size > 200) entries.removeAt(0)
        try {
            CrashLog.append(msg)
        } catch (_: Exception) {
        }
    }

    @Synchronized
    fun snapshot(): List<String> = entries.toList()
}
