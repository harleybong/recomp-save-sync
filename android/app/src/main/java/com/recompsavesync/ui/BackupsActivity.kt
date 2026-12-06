package com.recompsavesync.ui

import android.content.Context
import android.os.Bundle
import android.view.LayoutInflater
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
import com.recompsavesync.R
import com.recompsavesync.shizuku.ShizukuShell
import com.recompsavesync.sync.GameProfiles
import com.recompsavesync.sync.LocaleHelper
import com.recompsavesync.sync.LogStore
import com.recompsavesync.sync.SyncClient
import com.recompsavesync.sync.SyncEngine

/** Backups de um jogo — lista (via Shizuku) com restaurar.
 *  Restaurar faz backup do save atual antes de trocar. */
class BackupsActivity : AppCompatActivity() {

    private lateinit var container: LinearLayout
    private lateinit var tvEmpty: TextView
    private var gameId: String = ""
    private var gameName: String = ""

    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(LocaleHelper.wrap(newBase))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_backups)
        container = findViewById(R.id.backupsContainer)
        tvEmpty = findViewById(R.id.tvEmpty)
        gameId = intent.getStringExtra(MainActivity.EXTRA_GAME_ID) ?: ""
        val game = GameProfiles.byId(MainActivity.prefs(this), gameId)
        gameName = game?.name ?: gameId
        findViewById<TextView>(R.id.tvTitle).text =
            "${getString(R.string.backups_title)} — $gameName"
        refresh()
    }

    private fun refresh() {
        container.removeAllViews()
        tvEmpty.visibility = android.view.View.GONE
        Thread {
            val stamps = try {
                ShizukuShell.listDirs("${SyncEngine.BACKUP_ROOT}/$gameId")
                    .sortedDescending()
            } catch (_: Exception) {
                emptyList()
            }
            runOnUiThread {
                if (stamps.isEmpty()) {
                    tvEmpty.visibility = android.view.View.VISIBLE
                    return@runOnUiThread
                }
                for (stamp in stamps) {
                    container.addView(buildRow(stamp))
                }
            }
        }.start()
    }

    private fun buildRow(stamp: String): android.view.View {
        val row = LayoutInflater.from(this).inflate(
            R.layout.item_game_card, container, false)
        row.findViewById<android.view.View>(R.id.btnMenu).visibility = android.view.View.GONE
        // "20261205-143022" -> "05/12/2026 14:30"
        val pretty = run {
            val d = stamp.take(8)
            val t = stamp.substringAfter("-").take(4)
            if (d.length == 8 && t.length >= 4)
                "${d.substring(6, 8)}/${d.substring(4, 6)}/${d.substring(0, 4)} " +
                    "${t.substring(0, 2)}:${t.substring(2, 4)}"
            else stamp
        }
        row.findViewById<TextView>(R.id.tvStatus).text = ""
        row.findViewById<TextView>(R.id.tvName).text = pretty
        row.findViewById<TextView>(R.id.tvName).textSize = 15f
        val tvLast = row.findViewById<TextView>(R.id.tvLastSync)
        Thread {
            val n = ShizukuShell.countFiles("${SyncEngine.BACKUP_ROOT}/$gameId/$stamp")
            runOnUiThread { tvLast.text = "$n arquivo(s)" }
        }.start()
        val btn = row.findViewById<Button>(R.id.btnSync)
        btn.text = getString(R.string.btn_restore)
        btn.setOnClickListener { confirmRestore(stamp) }
        return row
    }

    private fun confirmRestore(stamp: String) {
        AlertDialog.Builder(this)
            .setTitle(R.string.btn_restore)
            .setMessage(R.string.restore_confirm)
            .setPositiveButton(R.string.btn_restore) { _, _ -> restore(stamp) }
            .setNegativeButton(R.string.btn_cancel, null)
            .show()
    }

    private fun restore(stamp: String) {
        val game = GameProfiles.byId(MainActivity.prefs(this), gameId) ?: return
        val prefs = MainActivity.prefs(this)
        val host = prefs.getString("pc_ip", "")?.trim() ?: ""
        val token = prefs.getString("token", "")?.trim() ?: ""
        Thread {
            try {
                val client = SyncClient(host, 8765, token)
                val engine = SyncEngine(game, client) { LogStore.log(it) }
                val n = engine.restoreBackup(stamp)
                runOnUiThread {
                    if (n > 0) {
                        Toast.makeText(this, R.string.restore_done, Toast.LENGTH_LONG).show()
                        LogStore.log("$gameName: backup $stamp restaurado ($n arquivo(s)).")
                    } else {
                        Toast.makeText(this, R.string.restore_failed, Toast.LENGTH_LONG).show()
                    }
                    refresh()
                }
            } catch (e: Exception) {
                runOnUiThread {
                    Toast.makeText(this, R.string.restore_failed, Toast.LENGTH_LONG).show()
                }
                LogStore.log("$gameName: erro ao restaurar: ${e.message}")
            }
        }.start()
    }
}
