package com.recompsavesync.sync

import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Registro simples das últimas ações (máx. 300 linhas em memória).
 *  A tela principal NÃO mostra log técnico — ele vive na tela
 *  "Registro" (LogActivity).
 *
 *  Desde a 0.1.1, cada linha também é guardada em arquivo pelo
 *  CrashLog — antes o registro era só em memória e sumia quando o
 *  app fechava com bug, sem deixar como saber o que aconteceu.
 *
 *  Log enxuto (1.1.10): só eventos relevantes ficam no registro —
 *  início/fim de sync, erros e mudanças de modo. As verificações
 *  de rotina que correm sozinhas (descoberta, ping, abertura de
 *  seletor, toques em botão) são descartadas aqui, antes de
 *  guardar em memória e em arquivo. */
object LogStore {
    private val entries = mutableListOf<String>()

    // Rotina que não vale guardar: verificações que correm sozinhas
    // de tempos em tempos e não dizem nada de novo. O sync em si
    // ("... sincronizado.") e os erros continuam a ser guardados.
    private val routinePrefixes = listOf(
        "Descoberta: nenhum PC encontrado.",
        "PC encontrado:",
        "Descoberta periódica: um jogo está aberto.",
        "Descoberta periódica: fora da Wi-Fi permitida.",
        "Descoberta periódica: bateria baixa",
        "Descoberta periódica: Shizuku sem permissão",
        "Descoberta periódica: PC ",
        "PC respondeu ao ping",
        "A abrir o seletor",
        "Botão tocado",
        "syncNow (",
        "Origem PC — a verificar",
        "a testar a ligação com o PC",
        "Último sync diário:",
    )

    // Leveza (1.1.0): um só SimpleDateFormat reutilizado — antes
    // criava-se um por linha de log. Seguro aqui: log() é
    // @Synchronized, por isso o formato nunca é usado em paralelo.
    private val timeFormat = SimpleDateFormat("HH:mm:ss", Locale.getDefault())

    @Synchronized
    fun log(msg: String) {
        if (routinePrefixes.any { msg.startsWith(it) }) return
        val now = timeFormat.format(Date())
        entries.add("[$now] $msg")
        while (entries.size > 300) entries.removeAt(0)
        try {
            CrashLog.append(msg)
        } catch (_: Exception) {
        }
    }

    @Synchronized
    fun snapshot(): List<String> = entries.toList()

    /** Últimas [maxLines] linhas de um texto de registro (3.0.1):
     *  a tela de Registro abre curta com isto e só mostra o
     *  inteiro ao tocar em Ver registro inteiro. */
    fun lastLines(text: String, maxLines: Int): String {
        if (maxLines <= 0) return ""
        val lines = text.trim().lines()
        return lines.takeLast(maxLines).joinToString("\n")
    }

    @Synchronized
    fun clear() {
        entries.clear()
    }
}
