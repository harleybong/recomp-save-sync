package com.wwhdsync.ui

import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.provider.Settings
import android.widget.Button
import android.widget.EditText
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import com.wwhdsync.R
import com.wwhdsync.shizuku.ShizukuShell
import com.wwhdsync.sync.LogStore
import com.wwhdsync.sync.SyncClient
import rikka.shizuku.Shizuku

/** Tela de ligação — IP/token do PC, descoberta, Shizuku e acesso de uso.
 *  Fica fora da tela principal para ela continuar limpa. */
class ConnectionActivity : AppCompatActivity() {

    private lateinit var etPcIp: EditText
    private lateinit var etToken: EditText
    private lateinit var tvPcResult: TextView
    private lateinit var tvShizuku: TextView

    private val permListener =
        Shizuku.OnRequestPermissionResultListener { _, grantResult ->
            runOnUiThread {
                if (grantResult == PackageManager.PERMISSION_GRANTED) {
                    refreshShizuku()
                    Toast.makeText(this, "Permissão do Shizuku concedida.", Toast.LENGTH_LONG).show()
                } else {
                    Toast.makeText(this, "Permissão do Shizuku negada.", Toast.LENGTH_LONG).show()
                }
            }
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_connection)
        etPcIp = findViewById(R.id.etPcIp)
        etToken = findViewById(R.id.etToken)
        tvPcResult = findViewById(R.id.tvPcResult)
        tvShizuku = findViewById(R.id.tvShizuku)

        val prefs = MainActivity.prefs(this)
        etPcIp.setText(prefs.getString("pc_ip", ""))
        etToken.setText(prefs.getString("token", ""))

        findViewById<Button>(R.id.btnFindPc).setOnClickListener { findPc() }
        findViewById<Button>(R.id.btnShizuku).setOnClickListener {
            if (!ShizukuShell.isRunning()) {
                Toast.makeText(this, "Abra o app Shizuku e inicie-o primeiro.", Toast.LENGTH_LONG).show()
            } else if (!ShizukuShell.requestPermission(MainActivity.SHIZUKU_REQ)) {
                Toast.makeText(this, "Não consegui pedir a permissão — abra o Shizuku e inicie-o primeiro.", Toast.LENGTH_LONG).show()
            }
        }
        findViewById<Button>(R.id.btnUsage).setOnClickListener {
            startActivity(Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS))
        }
        findViewById<Button>(R.id.btnSave).setOnClickListener {
            saveSettings()
            Toast.makeText(this, "Ligação salva.", Toast.LENGTH_SHORT).show()
            finish()
        }

        Shizuku.addRequestPermissionResultListener(permListener)
        refreshShizuku()
    }

    override fun onDestroy() {
        try {
            Shizuku.removeRequestPermissionResultListener(permListener)
        } catch (_: Exception) {
        }
        super.onDestroy()
    }

    private fun saveSettings() {
        MainActivity.prefs(this).edit()
            .putString("pc_ip", etPcIp.text.toString().trim())
            .putString("token", etToken.text.toString().trim())
            .apply()
    }

    private fun refreshShizuku() {
        tvShizuku.text = try {
            when {
                !ShizukuShell.isRunning() -> getString(R.string.status_shizuku_off)
                !ShizukuShell.hasPermission() -> getString(R.string.status_shizuku_no_perm)
                else -> getString(R.string.status_shizuku_ok)
            }
        } catch (_: Exception) {
            getString(R.string.status_shizuku_off)
        }
    }

    private fun findPc() {
        tvPcResult.text = "Procurando o PC na rede…"
        Thread {
            try {
                val found = SyncClient.discover()
                runOnUiThread {
                    if (found.isEmpty()) {
                        tvPcResult.text = getString(R.string.pc_not_found)
                        LogStore.log("Descoberta: nenhum PC encontrado.")
                    } else {
                        val host = found[0].getString("host")
                        etPcIp.setText(host)
                        saveSettings()
                        tvPcResult.text = getString(R.string.pc_found, host)
                        LogStore.log("PC encontrado: $host")
                    }
                }
            } catch (e: Exception) {
                runOnUiThread { tvPcResult.text = getString(R.string.pc_not_found) }
                LogStore.log("Descoberta falhou: ${e.message}")
            }
        }.start()
    }
}
