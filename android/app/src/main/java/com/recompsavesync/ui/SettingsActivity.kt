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
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import androidx.core.content.ContextCompat
import com.recompsavesync.BuildConfig
import com.recompsavesync.R
import com.recompsavesync.sync.ApkInstaller
import com.recompsavesync.sync.DailySyncScheduler
import com.recompsavesync.sync.DiscoveryScheduler
import com.recompsavesync.sync.GameMonitorService
import com.recompsavesync.sync.LocaleHelper
import com.recompsavesync.sync.LogStore
import com.recompsavesync.sync.ThemeHelper
import com.recompsavesync.sync.UpdateChecker

/** Configurações (1.1.0) - idioma, tema, atualizações e recuperação.
 *
 *  Idioma: segue o sistema por padrão; a troca aplica-se ao
 *  recriar a tela (o locale é aplicado em attachBaseContext).
 *  Tema: Claro por padrão, Escuro e OLED (ver ThemeHelper).
 *  Atualizações: verificação manual nas releases do GitHub; o
 *  download abre o instalador do sistema - sem root não há
 *  instalação silenciosa.
 *  Recuperação: orientação para desativar a otimização de bateria,
 *  sem a qual o Android pode atrasar (ou impedir) o reinício do
 *  monitoramento depois de o sistema matar o app.
 *  Só o PC dispara (1.1.3): desliga o monitoramento contínuo e o
 *  celular só visita o PC no intervalo escolhido - economia de
 *  bateria; o sync ao fechar um jogo no celular passa a levar até
 *  esse intervalo.
 */
class SettingsActivity : BaseActivity() {
    override val navDest: NavDest = NavDest.OPTIONS

    private lateinit var tvUpdateStatus: TextView
    private lateinit var tvBatteryOpt: TextView


    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_settings)
        // Barra flutuante (1.1.7): Configurações é a aba ativa aqui.
        SupportSection.bind(this)
        // Apoie o projeto (1.1.10): seção no fim da tela.

        tvUpdateStatus = findViewById(R.id.tvUpdateStatus)
        savedInstanceState?.getString("update_status")?.let {
            tvUpdateStatus.text = it
        }
        tvBatteryOpt = findViewById(R.id.tvBatteryOpt)
        findViewById<TextView>(R.id.tvVersion).text =
            getString(R.string.update_current, BuildConfig.VERSION_NAME)

        // Idioma - o ouvinte só é ligado DEPOIS do estado inicial,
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

        // Interface: normal ou vidro (Liquid Glass). A troca recria
        // a tela para a pele nova valer em tudo, barra incluida.
        val rgInterface = findViewById<RadioGroup>(R.id.rgInterface)
        if (ThemeHelper.isGlass(this)) {
            rgInterface.check(R.id.rbInterfaceGlass)
        } else {
            rgInterface.check(R.id.rbInterfaceNormal)
        }
        rgInterface.setOnCheckedChangeListener { _, checkedId ->
            val mode = if (checkedId == R.id.rbInterfaceGlass) {
                ThemeHelper.INTERFACE_GLASS
            } else {
                ThemeHelper.INTERFACE_NORMAL
            }
            if (mode != ThemeHelper.interfaceMode(this)) {
                ThemeHelper.setInterface(this, mode)
                LogStore.log("Interface alterada para: $mode")
                recreate()
            }
        }

        // Tema - o AppCompatDelegate recria a tela sozinho. No vidro
        // o tema normal fica guardado e volta ao sair do vidro.
        val rgTheme = findViewById<RadioGroup>(R.id.rgTheme)
        if (ThemeHelper.isGlass(this)) {
            for (i in 0 until rgTheme.childCount) {
                rgTheme.getChildAt(i).isEnabled = false
            }
            rgTheme.alpha = 0.45f
        }
        when (ThemeHelper.current(this)) {
            ThemeHelper.THEME_DARK -> rgTheme.check(R.id.rbThemeDark)
            ThemeHelper.THEME_OLED -> rgTheme.check(R.id.rbThemeOled)
            else -> rgTheme.check(R.id.rbThemeLight)
        }
        rgTheme.setOnCheckedChangeListener { _, checkedId ->
            val mode = when (checkedId) {
                R.id.rbThemeDark -> ThemeHelper.THEME_DARK
                R.id.rbThemeOled -> ThemeHelper.THEME_OLED
                else -> ThemeHelper.THEME_LIGHT
            }
            if (mode != ThemeHelper.current(this)) {
                ThemeHelper.set(this, mode)
                LogStore.log("Tema alterado para: $mode")
                recreate()
            }
        }

        // Sync diario das 06:00: veio da home na 3.0 normal para a
        // home ficar identica a previa. Estado lido antes do ouvinte.
        val swDailySync = findViewById<Switch>(R.id.swDailySync)
        val tvLastDailySync = findViewById<TextView>(R.id.tvLastDailySync)
        fun refreshLastDailySync() {
            val last = MainActivity.prefs(this)
                .getLong(DailySyncScheduler.KEY_LAST_DAILY_SYNC, 0L)
            tvLastDailySync.text = if (last > 0L) {
                val whenText = java.text.SimpleDateFormat(
                    "dd/MM/yyyy HH:mm", java.util.Locale.getDefault())
                    .format(java.util.Date(last))
                getString(R.string.last_daily_sync, whenText)
            } else {
                getString(R.string.last_daily_sync_never)
            }
        }
        swDailySync.isChecked = DailySyncScheduler.isEnabled(this)
        refreshLastDailySync()
        swDailySync.setOnCheckedChangeListener { _, checked ->
            DailySyncScheduler.setEnabled(this, checked)
            refreshLastDailySync()
        }

        // Só o PC dispara o sync (1.1.3) - modo de economia de
        // bateria: desliga o monitoramento contínuo e o celular só
        // visita o PC de tempos em tempos (DiscoveryWorker). A troca
        // aplica-se logo: ao ligar, o serviço para e a visita é
        // agendada no intervalo escolhido; ao desligar, o serviço
        // volta e a visita volta aos 30 min.
        val swPcTrigger = findViewById<Switch>(R.id.swPcTrigger)
        val rgCheckin = findViewById<RadioGroup>(R.id.rgCheckin)
        swPcTrigger.isChecked = DiscoveryScheduler.isPcTriggerMode(this)
        // Com o modo só manual ligado, o modo só-PC e o intervalo
        // da visita ficam desativados - nada roda em 2º plano.
        swPcTrigger.isEnabled = !DiscoveryScheduler.isManualOnlyMode(this)
        rgCheckin.check(
            checkinRadioId(DiscoveryScheduler.checkinIntervalMin(this)))
        setCheckinEnabled(rgCheckin, swPcTrigger.isChecked &&
            !DiscoveryScheduler.isManualOnlyMode(this))
        swPcTrigger.setOnCheckedChangeListener { _, checked ->
            DiscoveryScheduler.setPcTriggerMode(this, checked)
            setCheckinEnabled(rgCheckin, checked)
            if (checked) {
                try {
                    stopService(Intent(this, GameMonitorService::class.java))
                } catch (_: Exception) {
                }
                DiscoveryScheduler.ensureScheduled(this)
                LogStore.log("Modo só-PC ativado: monitoramento contínuo "
                    + "parado; visita ao PC a cada "
                    + "${DiscoveryScheduler.checkinIntervalMin(this)} min.")
            } else {
                DiscoveryScheduler.ensureScheduled(this)
                try {
                    ContextCompat.startForegroundService(
                        this, Intent(this, GameMonitorService::class.java))
                } catch (_: Exception) {
                }
                LogStore.log("Modo só-PC desligado: monitoramento "
                    + "contínuo retomado.")
            }
        }
        rgCheckin.setOnCheckedChangeListener { _, checkedId ->
            val minutes = when (checkedId) {
                R.id.rbCheckin30 -> 30L
                R.id.rbCheckin60 -> 60L
                R.id.rbCheckin360 -> 360L
                R.id.rbCheckin720 -> 720L
                R.id.rbCheckin1440 -> 1440L
                else -> 15L
            }
            if (minutes != DiscoveryScheduler.checkinIntervalMin(this)) {
                DiscoveryScheduler.setCheckinIntervalMin(this, minutes)
                DiscoveryScheduler.ensureScheduled(this)
                LogStore.log("Intervalo da visita ao PC: $minutes min.")
            }
        }

        // Só sincronizar manualmente (1.1.9) - o app nunca roda em
        // 2º plano: sem monitoramento, sem visita ao PC e sem sync
        // diário. O sync só acontece ao tocar em Sincronizar com o
        // app aberto. A troca aplica-se logo: ao ligar, o serviço
        // para e os trabalhos periódicos são cancelados; ao
        // desligar, tudo volta conforme as outras configurações.
        val swManualOnly = findViewById<Switch>(R.id.swManualOnly)
        swManualOnly.isChecked = DiscoveryScheduler.isManualOnlyMode(this)
        swManualOnly.setOnCheckedChangeListener { _, checked ->
            DiscoveryScheduler.setManualOnlyMode(this, checked)
            swPcTrigger.isEnabled = !checked
            setCheckinEnabled(rgCheckin, swPcTrigger.isChecked && !checked)
            if (checked) {
                try {
                    stopService(Intent(this, GameMonitorService::class.java))
                } catch (_: Exception) {
                }
                DiscoveryScheduler.ensureScheduled(this)
                DailySyncScheduler.ensureScheduled(this)
                LogStore.log("Modo só manual ativado: nada roda em "
                    + "2º plano; o sync só acontece ao tocar em "
                    + "Sincronizar.")
            } else {
                DiscoveryScheduler.ensureScheduled(this)
                DailySyncScheduler.ensureScheduled(this)
                if (!DiscoveryScheduler.isPcTriggerMode(this)) {
                    try {
                        ContextCompat.startForegroundService(
                            this, Intent(this, GameMonitorService::class.java))
                    } catch (_: Exception) {
                    }
                }
                LogStore.log("Modo só manual desligado: monitoramento "
                    + "e trabalhos periódicos retomados.")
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

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        if (::tvUpdateStatus.isInitialized) {
            outState.putString("update_status", tvUpdateStatus.text.toString())
        }
    }

    /** Botão do intervalo da visita ao PC para um dado valor. */
    private fun checkinRadioId(minutes: Long): Int = when (minutes) {
        30L -> R.id.rbCheckin30
        60L -> R.id.rbCheckin60
        360L -> R.id.rbCheckin360
        720L -> R.id.rbCheckin720
        1440L -> R.id.rbCheckin1440
        else -> R.id.rbCheckin15
    }

    /** Ativa/desativa os botões do intervalo - só fazem sentido com
     *  o modo só-PC ligado. (O RadioGroup não propaga o enabled aos
     *  filhos, por isso o ciclo.) */
    private fun setCheckinEnabled(rg: RadioGroup, enabled: Boolean) {
        for (i in 0 until rg.childCount) rg.getChildAt(i).isEnabled = enabled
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

    /** Pede ao sistema para tirar o app da otimização de bateria -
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
                            .setMessage(getString(R.string.update_no_silent))
                            .setPositiveButton(R.string.update_download) { _, _ ->
                                downloadAndInstall(release)
                            }
                            .setNegativeButton(R.string.btn_cancel, null)
                            .showWithClose(getString(R.string.update_available, release.version))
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
            val apk = UpdateChecker.downloadApk(this, release) { pct ->
                runOnUiThread {
                    tvUpdateStatus.text =
                        getString(R.string.update_downloading_progress, pct)
                }
            }
            runOnUiThread {
                when {
                    apk == null -> {
                        tvUpdateStatus.text =
                            getString(R.string.update_download_failed)
                        LogStore.log("Atualização: falha ao baixar o APK.")
                        androidx.appcompat.app.AlertDialog.Builder(this)
                            .setMessage(R.string.update_download_failed)
                            .setPositiveButton(R.string.update_retry) { _, _ ->
                                downloadAndInstall(release)
                            }
                            .setNegativeButton(R.string.btn_cancel, null)
                            .showWithClose(null)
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
