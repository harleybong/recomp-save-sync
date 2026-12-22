package com.recompsavesync.ui

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.view.View
import android.widget.Button
import android.widget.TextView
import android.widget.Toast
import com.recompsavesync.R
import com.recompsavesync.sync.CrashLog
import com.recompsavesync.sync.LocaleHelper
import com.recompsavesync.sync.LogStore

/** Registro - tela secundária com as últimas ações.
 *
 *  Desde a 0.1.1 o registro é persistente (arquivo): se o app fechou
 *  com bug, o último crash aparece no topo desta tela, com o stack
 *  trace completo, e o botão Compartilhar manda o texto para
 *  WhatsApp/e-mail - sem precisar de logcat nem de PC.
 *
 *  Abre curto (3.0.1): resumo + últimas linhas, com botão claro
 *  Ver registro inteiro para expandir (e recolher de volta). O
 *  compartilhar manda sempre o registro inteiro, expandido ou não. */
class LogActivity : BaseActivity() {
    override val navDest: NavDest = NavDest.HISTORY

    companion object {
        private const val SHORT_LINES = 12
        private const val KEY_EXPANDED = "log_expanded"
    }

    private var logExpanded = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_log)
        // Barra flutuante (1.1.7): Log é a aba ativa aqui.
        SupportSection.bind(this)
        // Apoie o projeto (1.1.10): seção no fim da tela.
        val tvLog = findViewById<TextView>(R.id.tvLog)
        val tvLogSummary = findViewById<TextView>(R.id.tvLogSummary)
        val btnToggleLog = findViewById<Button>(R.id.btnToggleLog)
        logExpanded = savedInstanceState?.getBoolean(KEY_EXPANDED) ?: false

        val crash = try { CrashLog.lastCrash() } catch (_: Exception) { null }
        val persisted = try { CrashLog.readLog() } catch (_: Exception) { "" }
        val memory = LogStore.snapshot()

        val parts = mutableListOf<String>()
        if (!crash.isNullOrBlank()) {
            parts += getString(R.string.log_crash_header) + "\n" + crash
        }
        val logText = persisted.ifBlank { memory.joinToString("\n") }
        if (logText.isNotBlank()) parts += logText
        val full = parts.joinToString("\n\n").trim()
        // Curto: últimas linhas do registro (o stack do crash só
        // no inteiro; o cabeçalho dele avisa no resumo). Sem
        // registro, o curto sai do próprio texto inteiro.
        val shortSource = logText.ifBlank { full }
        val short = LogStore.lastLines(shortSource, SHORT_LINES)
        val totalLines = if (full.isBlank()) 0 else full.lines().size
        val shortLines = if (short.isBlank()) 0 else short.lines().size
        val canExpand = full.isNotBlank() && totalLines > shortLines

        fun renderLog() {
            when {
                full.isBlank() -> {
                    tvLogSummary.visibility = View.GONE
                    tvLog.text = getString(R.string.log_empty)
                    btnToggleLog.visibility = View.GONE
                }
                !canExpand || logExpanded -> {
                    tvLogSummary.visibility = View.VISIBLE
                    tvLogSummary.text =
                        getString(R.string.log_summary_all, totalLines)
                    tvLog.text = full
                    btnToggleLog.visibility =
                        if (canExpand) View.VISIBLE else View.GONE
                    btnToggleLog.text = getString(R.string.log_show_less)
                }
                else -> {
                    tvLogSummary.visibility = View.VISIBLE
                    val summary = getString(
                        R.string.log_summary, shortLines, totalLines)
                    tvLogSummary.text = if (crash.isNullOrBlank()) {
                        summary
                    } else {
                        getString(R.string.log_crash_header) + "\n" + summary
                    }
                    tvLog.text = short
                    btnToggleLog.visibility = View.VISIBLE
                    btnToggleLog.text = getString(R.string.log_show_all)
                }
            }
        }
        renderLog()
        btnToggleLog.setOnClickListener {
            logExpanded = !logExpanded
            renderLog()
        }

        findViewById<Button>(R.id.btnShareLog).setOnClickListener {
            if (full.isBlank()) {
                Toast.makeText(this, R.string.log_empty, Toast.LENGTH_SHORT).show()
                return@setOnClickListener
            }
            val send = Intent(Intent.ACTION_SEND).apply {
                type = "text/plain"
                putExtra(Intent.EXTRA_SUBJECT, getString(R.string.log_share_subject))
                putExtra(Intent.EXTRA_TEXT, full.take(100_000))
            }
            try {
                startActivity(Intent.createChooser(send, getString(R.string.share_log)))
            } catch (e: Exception) {
                Toast.makeText(this, getString(R.string.toast_share_failed, e.message ?: ""), Toast.LENGTH_LONG).show()
            }
        }
        findViewById<Button>(R.id.btnClearCrash).setOnClickListener {
            try {
                CrashLog.clearCrash()
                CrashLog.clearLog()
                LogStore.clear()
            } catch (_: Exception) {
            }
            Toast.makeText(this, R.string.toast_error_log_cleared, Toast.LENGTH_SHORT).show()
            recreate()
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean(KEY_EXPANDED, logExpanded)
    }
}
