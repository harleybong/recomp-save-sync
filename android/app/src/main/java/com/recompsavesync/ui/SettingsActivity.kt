package com.recompsavesync.ui

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import android.widget.Button
import android.widget.RadioGroup
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import com.recompsavesync.BuildConfig
import com.recompsavesync.R
import com.recompsavesync.sync.ApkInstaller
import com.recompsavesync.sync.LocaleHelper
import com.recompsavesync.sync.LogStore
import com.recompsavesync.sync.ThemeHelper
import com.recompsavesync.sync.UpdateChecker

/** Configurações (1.1.0) — idioma, tema, atualizações e recuperação.
 *
 *  Idioma: segue o sistema por padrão; a troca aplica-se ao
 *  recriar a tela (o locale é aplicado em attachBaseContext).
 *  Tema: escuro por padrão (ver ThemeHelper).
 *  Atualizações: verificação manual nas releases do GitHub; o
 *  download abre o instalador do sistema — sem root não há
 *  instalação silenciosa.
 *  Recuperação: orientação para desativar a otimização de bateria,
 *  sem a qual o Android pode atrasar (ou impedir) o reinício do
 *  monitoramento depois de o sistema matar o app.
 */
class SettingsActivity : AppCompatActivity() {

    private lateinit var tvUpdateStatus: TextView
    private lateinit var tvBatteryOpt: TextView

    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(LocaleHelper.wrap(newBase))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_settings)

        tvUpdateStatus = findViewById(R.id.tvUpdateStatus)
        tvBatteryOpt = findViewById(R.id.tvBatteryOpt)
        findViewById<TextView>(R.id.tvVersion).text =
            getString(R.string.update_current, BuildConfig.VERSION_NAME)

        // Idioma — o ouvinte só é ligado DEPOIS do estado inicial,
        // para o setChecked não disparar uma troca.
        val rgLanguage = findViewById<RadioGroup>(R.id.rgLanguage)
        when (LocaleHelper.current(this)) {
            LocaleHelper.LANG_PT -> rgLanguage.check(R.id.rbLangPt)
            LocaleHelper.LANG_EN -> rgLanguage.check(R.id.rbLangEn)
            LocaleHelper.LANG_ES -> rgLanguage.check(R.id.rbLangEs)
            else -> rgLanguage.check(R.id.rbLangSystem)
        }
        rgLanguage.setOnCheckedChangeListener { _, checkedId ->
            val code = when (checkedId) {
                R.id.rbLangPt -> LocaleHelper.LANG_PT
                R.id.rbLangEn -> LocaleHelper.LANG_EN
                R.id.rbLangEs -> LocaleHelper.LANG_ES
                else -> LocaleHelper.LANG_SYSTEM
            }
            if (code != LocaleHelper.current(this)) {
                LocaleHelper.set(this, code)
                LogStore.log("Idioma alterado para: $code")
                recreate()
            }
        }

        // Tema — o AppCompatDelegate recria a tela sozinho.
        val rgTheme = findViewById<RadioGroup>(R.id.rgTheme)
        when (ThemeHelper.current(this)) {
            ThemeHelper.THEME_LIGHT -> rgTheme.check(R.id.rbThemeLight)
            ThemeHelper.THEME_SYSTEM -> rgTheme.check(R.id.rbThemeSystem)
            else -> rgTheme.check(R.id.rbThemeDark)
        }
        rgTheme.setOnCheckedChangeListener { _, checkedId ->
            val mode = when (checkedId) {
                R.id.rbThemeLight -> ThemeHelper.THEME_LIGHT
                R.id.rbThemeSystem -> ThemeHelper.THEME_SYSTEM
                else -> ThemeHelper.THEME_DARK
            }
            if (mode != ThemeHelper.current(this)) {
                ThemeHelper.set(this, mode)
                LogStore.log("Tema alterado para: $mode")
            }
        }

        findViewById<Button>(R.id.btnCheckUpdate).setOnClickListener {
            checkUpdate()
        }
        findViewById<Button>(R.id.btnBatteryOpt).setOnClickListener {
            requestBatteryExemption()
        }
        refreshBatteryOpt()
    }

    override fun onResume() {
        super.onResume()
        refreshBatteryOpt()
    }

    private fun refreshBatteryOpt() {
        val exempt = isBatteryExempt()
        tvBatteryOpt.text = getString(
            if (exempt) R.string.battery_opt_status_ok
            else R.string.battery_opt_status_off)
        findViewById<Button>(R.id.btnBatteryOpt).isEnabled = !exempt
    }

    private fun isBatteryExempt(): Boolean = try {
        val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            pm.isIgnoringBatteryOptimizations(packageName)
        } else true
    } catch (_: Exception) {
        false
    }

    /** Pede ao sistema para tirar o app da otimização de bateria —
     *  é o utilizador que aceita no diálogo do sistema. */
    private fun requestBatteryExemption() {
        try {
            val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS)
                .apply { data = Uri.parse("package:$packageName") }
            startActivity(intent)
            LogStore.log("Otimização de bateria: pedido de isenção aberto.")
        } catch (_: Exception) {
            // Alguns aparelhos bloqueiam o pedido direto: abre a
            // lista do sistema para o utilizador escolher o app.
            try {
                startActivity(
                    Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
            } catch (_: Exception) {
                Toast.makeText(this, R.string.battery_opt_failed,
                    Toast.LENGTH_LONG).show()
            }
        }
    }

    private fun checkUpdate() {
        tvUpdateStatus.text = getString(R.string.update_checking)
        Thread {
            val release = UpdateChecker.latest()
            UpdateChecker.markChecked(this)
            runOnUiThread {
                when {
                    release == null -> {
                        tvUpdateStatus.text = getString(R.string.update_none)
                        LogStore.log("Verificação de atualização: sem resposta.")
                    }
                    !UpdateChecker.isNewer(BuildConfig.VERSION_NAME, release.version) -> {
                        tvUpdateStatus.text = getString(R.string.update_latest)
                    }
                    else -> {
                        tvUpdateStatus.text =
                            getString(R.string.update_available, release.version)
                        LogStore.log("Atualização disponível: ${release.tag}")
                        androidx.appcompat.app.AlertDialog.Builder(this)
                            .setTitle(getString(R.string.update_available, release.version))
                            .setMessage(getString(R.string.update_no_silent))
                            .setPositiveButton(R.string.update_download) { _, _ ->
                                downloadAndInstall(release)
                            }
                            .setNegativeButton(R.string.btn_cancel, null)
                            .show()
                    }
                }
            }
        }.start()
    }

    private fun downloadAndInstall(release: UpdateChecker.Release) {
        if (release.apkUrl == null) {
            tvUpdateStatus.text = getString(R.string.update_no_apk)
            return
        }
        tvUpdateStatus.text = getString(R.string.update_downloading)
        Thread {
            val apk = UpdateChecker.downloadApk(this, release)
            runOnUiThread {
                when {
                    apk == null -> {
                        tvUpdateStatus.text =
                            getString(R.string.update_download_failed)
                        LogStore.log("Atualização: falha ao baixar o APK.")
                    }
                    else -> {
                        if (!ApkInstaller.installApk(this, apk)) {
                            tvUpdateStatus.text =
                                getString(R.string.update_download_failed)
                        } else {
                            tvUpdateStatus.text =
                                getString(R.string.update_available, release.version)
                        }
                    }
                }
            }
        }.start()
    }
}
