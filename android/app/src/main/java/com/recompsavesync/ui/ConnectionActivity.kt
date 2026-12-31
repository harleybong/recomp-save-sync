package com.recompsavesync.ui

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.provider.Settings
import android.view.View
import android.widget.Button
import android.widget.EditText
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import com.recompsavesync.R
import com.recompsavesync.shizuku.ShizukuInstaller
import com.recompsavesync.shizuku.ShizukuShell
import com.recompsavesync.sync.LocaleHelper
import com.recompsavesync.sync.LogStore
import com.recompsavesync.sync.ForegroundCheck
import com.recompsavesync.sync.GameProfiles
import com.recompsavesync.sync.SyncClient
import com.recompsavesync.sync.WifiGate
import rikka.shizuku.Shizuku

/** Tela de ligação - IP/token do PC, descoberta, Shizuku e acesso de uso.
 *  Fica fora da tela principal para ela continuar limpa. */
class ConnectionActivity : BaseActivity() {
    override val navDest: NavDest = NavDest.PAIR

    companion object {
        private const val LOCATION_REQ = 2001
    }

    private lateinit var etPcIp: EditText
    private lateinit var etToken: EditText
    private lateinit var tvPcResult: TextView
    private lateinit var tvShizuku: TextView
    private lateinit var btnInstallShizuku: Button
    private lateinit var btnOpenShizuku: Button
    private lateinit var tvShizukuPairing: TextView
    private lateinit var etAllowedWifis: EditText
    private lateinit var tvWifiCurrent: TextView
    private lateinit var swWifiSpecific: Switch

    private val permListener =
        Shizuku.OnRequestPermissionResultListener { _, grantResult ->
            runOnUiThread {
                if (grantResult == PackageManager.PERMISSION_GRANTED) {
                    refreshShizuku()
                    Toast.makeText(this, R.string.toast_shizuku_granted, Toast.LENGTH_LONG).show()
                } else {
                    Toast.makeText(this, R.string.toast_shizuku_denied, Toast.LENGTH_LONG).show()
                }
            }
        }


    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_connection)
        // Barra flutuante (1.1.7): Ligação é a aba ativa aqui.
        SupportSection.bind(this)
        // Apoie o projeto (1.1.10): seção no fim da tela.
        etPcIp = findViewById(R.id.etPcIp)
        etToken = findViewById(R.id.etToken)
        tvPcResult = findViewById(R.id.tvPcResult)
        tvShizuku = findViewById(R.id.tvShizuku)
        btnInstallShizuku = findViewById(R.id.btnInstallShizuku)
        btnOpenShizuku = findViewById(R.id.btnOpenShizuku)
        tvShizukuPairing = findViewById(R.id.tvShizukuPairing)
        etAllowedWifis = findViewById(R.id.etAllowedWifis)
        tvWifiCurrent = findViewById(R.id.tvWifiCurrent)

        val prefs = MainActivity.prefs(this)
        etPcIp.setText(prefs.getString("pc_ip", ""))
        etToken.setText(prefs.getString("token", ""))
        // Wi-Fi permitida (1.0.1): SSIDs separados por vírgula;
        // vazio = qualquer rede.
        etAllowedWifis.setText(
            WifiGate.getAllowed(this).sorted().joinToString(", "))
        // Interruptor de redes especificas (3.0.1) fica aqui na
        // Ligacao, nao nos Ajustes (correcao dele em 22/12/2026).
        swWifiSpecific = findViewById(R.id.swWifiSpecific)
        swWifiSpecific.isChecked = WifiGate.isSpecificOnly(this)
        swWifiSpecific.setOnCheckedChangeListener { _, checked ->
            WifiGate.setAllowed(this, parseAllowedField())
            WifiGate.setSpecificOnly(this, checked)
            LogStore.log(
                if (checked) "Wi-Fi especificas: ligado, sync so nas redes da lista."
                else "Wi-Fi especificas: desligado, qualquer rede serve.")
            refreshWifiCurrent()
        }

        findViewById<Button>(R.id.btnFindPc).setOnClickListener { findPc() }
        findViewById<Button>(R.id.btnDiagnostics).setOnClickListener { runDiagnostics() }
        findViewById<Button>(R.id.btnUseCurrentWifi).setOnClickListener {
            useCurrentWifi()
        }
        findViewById<Button>(R.id.btnShizuku).setOnClickListener {
            if (!ShizukuShell.isRunning()) {
                Toast.makeText(this, R.string.toast_shizuku_open_first, Toast.LENGTH_LONG).show()
            } else if (!ShizukuShell.requestPermission(MainActivity.SHIZUKU_REQ)) {
                Toast.makeText(this, R.string.toast_shizuku_permission_failed, Toast.LENGTH_LONG).show()
            }
        }
        // Shizuku embutido (1.1.0): instala o APK que vem dentro
        // do app; o Shizuku continua sendo um app separado.
        btnInstallShizuku.setOnClickListener {
            if (!ShizukuInstaller.installFromAssets(this)) {
                Toast.makeText(this, R.string.shizuku_install_failed,
                    Toast.LENGTH_LONG).show()
            }
        }
        btnOpenShizuku.setOnClickListener {
            if (!ShizukuInstaller.openShizuku(this)) {
                Toast.makeText(this, R.string.shizuku_install_failed,
                    Toast.LENGTH_LONG).show()
            }
        }
        findViewById<Button>(R.id.btnUsage).setOnClickListener {
            startActivity(Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS))
        }
        findViewById<Button>(R.id.btnSave).setOnClickListener {
            saveSettings()
            Toast.makeText(this, R.string.toast_connection_saved, Toast.LENGTH_SHORT).show()
            finish()
        }

        Shizuku.addRequestPermissionResultListener(permListener)
        refreshShizuku()
        refreshWifiCurrent()
    }

    override fun onResume() {
        super.onResume()
        // A rede pode ter mudado enquanto a tela estava em pausa.
        refreshWifiCurrent()
        // O utilizador pode voltar do instalador do Shizuku.
        refreshShizuku()
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode != LOCATION_REQ) return
        if (grantResults.isNotEmpty()
            && grantResults[0] == PackageManager.PERMISSION_GRANTED
        ) {
            addCurrentWifiToField()
        } else {
            Toast.makeText(this, R.string.wifi_location_denied,
                Toast.LENGTH_LONG).show()
            refreshWifiCurrent()
        }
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
        WifiGate.setAllowed(this, parseAllowedField())
        if (::swWifiSpecific.isInitialized) {
            WifiGate.setSpecificOnly(this, swWifiSpecific.isChecked)
        }
    }

    /** SSIDs do campo, separados por vírgula, sem espaços nem vazios. */
    private fun parseAllowedField(): Set<String> =
        etAllowedWifis.text.toString().split(",")
            .map { it.trim() }
            .filter { it.isNotBlank() }
            .toSet()

    private fun refreshWifiCurrent() {
        val ssid = WifiGate.currentSsid(this)
        tvWifiCurrent.text = if (ssid != null) {
            getString(R.string.wifi_current, ssid)
        } else {
            getString(R.string.wifi_current_unknown)
        }
    }

    /** "Usar a rede Wi-Fi atual": lê o SSID e junta-o às redes
     *  permitidas. No Android 13+ ler o SSID exige a permissão de
     *  localização - explica-se o porquê antes de a pedir; sem ela,
     *  o utilizador digita o SSID à mão. */
    private fun useCurrentWifi() {
        if (!WifiGate.hasLocationPermission(this)) {
            androidx.appcompat.app.AlertDialog.Builder(this)
                .setMessage(R.string.wifi_location_why)
                .setPositiveButton(android.R.string.ok) { _, _ ->
                    requestPermissions(
                        arrayOf(Manifest.permission.ACCESS_FINE_LOCATION),
                        LOCATION_REQ,
                    )
                }
                .setNegativeButton(R.string.btn_cancel, null)
                .showWithClose(R.string.wifi_location_why_title)
            return
        }
        addCurrentWifiToField()
    }

    private fun addCurrentWifiToField() {
        val ssid = WifiGate.currentSsid(this)
        if (ssid == null) {
            Toast.makeText(this, R.string.wifi_current_unknown,
                Toast.LENGTH_LONG).show()
            refreshWifiCurrent()
            return
        }
        val current = parseAllowedField().toMutableSet()
        val added = current.add(ssid)
        etAllowedWifis.setText(current.sorted().joinToString(", "))
        if (added) {
            saveSettings()
            LogStore.log("Wi-Fi permitida: rede \"$ssid\" adicionada.")
        }
        Toast.makeText(this, getString(R.string.wifi_added_current, ssid),
            Toast.LENGTH_LONG).show()
        refreshWifiCurrent()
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
        // Shizuku embutido (1.1.0): "Instalar" só quando não está
        // instalado; "Abrir" + guia de pareamento quando está
        // instalado mas ainda não está rodando.
        val installed = try {
            ShizukuInstaller.isInstalled(this)
        } catch (_: Exception) {
            true
        }
        val running = try {
            ShizukuShell.isRunning()
        } catch (_: Exception) {
            false
        }
        btnInstallShizuku.visibility =
            if (!installed) View.VISIBLE else View.GONE
        val needsStart = installed && !running
        btnOpenShizuku.visibility =
            if (needsStart) View.VISIBLE else View.GONE
        tvShizukuPairing.visibility =
            if (needsStart) View.VISIBLE else View.GONE
    }

    private fun runDiagnostics() {
        saveSettings()
        val host = etPcIp.text.toString().trim()
        val token = etToken.text.toString().trim()
        Thread {
            val checks = mutableListOf<Pair<String, Boolean>>()
            val ping = if (host.isBlank()) -1 else try {
                SyncClient(host, 8765, token).pingCode()
            } catch (_: Exception) { -1 }
            checks += getString(R.string.diag_pc) to (ping == 200)
            checks += getString(R.string.diag_token) to token.isNotBlank()
            checks += getString(R.string.diag_wifi) to WifiGate.isAllowed(this)
            val shizukuOk = ShizukuShell.isRunning() && ShizukuShell.hasPermission()
            checks += getString(R.string.diag_shizuku) to shizukuOk
            val games = GameProfiles.load(MainActivity.prefs(this)).filter { it.enabled }
            for (game in games) {
                val folderOk = shizukuOk && try {
                    ShizukuShell.folderExists(game.androidSavePath)
                } catch (_: Exception) { false }
                checks += getString(R.string.diag_folder, game.name) to folderOk
                checks += getString(R.string.diag_game_closed, game.name) to
                    !ForegroundCheck.isForeground(this, game.androidPackage)
            }
            val clock = java.text.SimpleDateFormat(
                "dd/MM/yyyy HH:mm", java.util.Locale.getDefault())
                .format(java.util.Date())
            checks += getString(R.string.diag_clock, clock) to true
            val body = getString(R.string.diag_body) + "\n\n" + checks.joinToString("\n") {
                (if (it.second) getString(R.string.diag_ok) else getString(R.string.diag_fail)) + " - " + it.first
            }
            runOnUiThread {
                androidx.appcompat.app.AlertDialog.Builder(this)
                    .setMessage(body)
                    .setPositiveButton(android.R.string.ok, null)
                    .showWithClose(R.string.diag_title)
            }
        }.start()
    }

    private fun findPc() {
        // Descoberta fora da Wi-Fi permitida: nem o broadcast sai.
        if (!WifiGate.isAllowed(this)) {
            tvPcResult.text = getString(R.string.sync_wifi_not_allowed)
            Toast.makeText(this, R.string.sync_wifi_not_allowed,
                Toast.LENGTH_LONG).show()
            return
        }
        tvPcResult.text = getString(R.string.status_searching_pc)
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
