package com.recompsavesync.ui

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.widget.Button
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import com.recompsavesync.R
import com.recompsavesync.sync.CrashLog
import com.recompsavesync.sync.LocaleHelper
import com.recompsavesync.sync.LogStore

/** Registro — tela secundária com as últimas ações.
 *
 *  Desde a 0.1.1 o registro é persistente (arquivo): se o app fechou
 *  com bug, o último crash aparece no topo desta tela, com o stack
 *  trace completo, e o botão Compartilhar manda o texto para
 *  WhatsApp/e-mail — sem precisar de logcat nem de PC. */
class LogActivity : AppCompatActivity() {
    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(LocaleHelper.wrap(newBase))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_log)
        // Barra flutuante (1.1.7): Log é a aba ativa aqui.
        BottomNav.bind(this, BottomNav.Tab.LOG)
        SupportSection.bind(this)
        // Apoie o projeto (1.1.10): seção no fim da tela.
        val tvLog = findViewById<TextView>(R.id.tvLog)

        val crash = try { CrashLog.lastCrash() } catch (_: Exception) { null }
        val persisted = try { CrashLog.readLog() } catch (_: Exception) { "" }
        val memory = LogStore.snapshot()

        val parts = mutableListOf<String>()
        if (!crash.isNullOrBlank()) {
            parts += "===== ÚLTIMO FECHAMENTO COM ERRO =====\n$crash"
        }
        val logText = persisted.ifBlank { memory.joinToString("\n") }
        if (logText.isNotBlank()) parts += logText
        val full = parts.joinToString("\n\n").trim()
        tvLog.text = if (full.isBlank()) getString(R.string.log_empty) else full

        findViewById<Button>(R.id.btnShareLog).setOnClickListener {
            if (full.isBlank()) {
                Toast.makeText(this, R.string.log_empty, Toast.LENGTH_SHORT).show()
                return@setOnClickListener
            }
            val send = Intent(Intent.ACTION_SEND).apply {
                type = "text/plain"
                putExtra(Intent.EXTRA_SUBJECT, "Recomp Save Sync — registro")
                putExtra(Intent.EXTRA_TEXT, full.take(100_000))
            }
            try {
                startActivity(Intent.createChooser(send, getString(R.string.share_log)))
            } catch (e: Exception) {
                Toast.makeText(this, "Não consegui compartilhar: ${e.message}", Toast.LENGTH_LONG).show()
            }
        }
        findViewById<Button>(R.id.btnClearCrash).setOnClickListener {
            try {
                CrashLog.clearCrash()
                CrashLog.clearLog()
                LogStore.clear()
            } catch (_: Exception) {
            }
            Toast.makeText(this, "Registro de erro apagado.", Toast.LENGTH_SHORT).show()
            recreate()
        }
    }
}
