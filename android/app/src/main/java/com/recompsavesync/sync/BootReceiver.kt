package com.recompsavesync.sync

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.content.ContextCompat
import com.recompsavesync.ui.MainActivity

/** Recetor de boot / atualização do app (1.1.0) — recuperação após
 *  fechamento inesperado e após reinício do celular.
 *
 *  Ao ligar o aparelho (BOOT_COMPLETED) ou ao atualizar o app
 *  (MY_PACKAGE_REPLACED — o sistema mata o processo na atualização),
 *  o monitoramento e os trabalhos periódicos têm de voltar sozinhos,
 *  sem o utilizador abrir o app:
 *    - o sync diário (WorkManager) é reagendado;
 *    - a descoberta periódica (WorkManager) é reagendada;
 *    - o serviço de monitoramento (foreground, START_STICKY) é
 *      reiniciado — best-effort: no Android 12+, arrancar um
 *      foreground service a partir daqui pode ser recusado se o
 *      app estiver otimizado para bateria (ver a orientação em
 *      Configurações); o DiscoveryWorker cobre esse caso, porque
 *      o WorkManager corre sozinho mesmo sem o serviço.
 *
 *  Nada disto lança exceção: um recetor que falha não pode impedir
 *  o arranque do sistema.
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        val action = intent?.action ?: return
        if (action != Intent.ACTION_BOOT_COMPLETED &&
            action != Intent.ACTION_MY_PACKAGE_REPLACED
        ) return
        // Modo só manual (1.1.9): nada em 2º plano — nem reagendar
        // trabalhos, nem arrancar o serviço no boot.
        if (DiscoveryScheduler.isManualOnlyMode(context)) {
            try {
                LogStore.log("Modo só manual: nada retomado no boot.")
            } catch (_: Exception) {
            }
            return
        }
        try {
            LogStore.log("Recuperação após ${if (action == Intent.ACTION_BOOT_COMPLETED) "reinício do celular" else "atualização do app"}: a retomar.")
        } catch (_: Exception) {
        }
        try {
            DailySyncScheduler.ensureScheduled(context)
        } catch (_: Exception) {
        }
        try {
            DiscoveryScheduler.ensureScheduled(context)
        } catch (_: Exception) {
        }
        // Correção (1.1.6): com o modo "só o PC dispara" ligado, o
        // serviço nem é arrancado no boot — arrancá-lo para ele se
        // parar logo dá ForegroundServiceDidNotStartInTimeException
        // e fecha o app. A visita periódica ao PC (DiscoveryWorker)
        // continua a fazer o sync.
        if (!DiscoveryScheduler.isPcTriggerMode(context)) {
            try {
                ContextCompat.startForegroundService(
                    context, Intent(context, GameMonitorService::class.java))
            } catch (e: Exception) {
                // Android 12+ pode recusar o arranque em 2º plano — o
                // DiscoveryWorker (WorkManager) retoma a descoberta e o
                // sync na mesma; o serviço volta quando o app abrir.
                try {
                    LogStore.log("Recuperação: o serviço não arrancou no boot "
                        + "(${e.javaClass.simpleName}) — a descoberta periódica "
                        + "continua pelo WorkManager.")
                } catch (_: Exception) {
                }
            }
        }
        try {
            MainActivity.prefs(context).edit()
                .putLong(KEY_LAST_BOOT_RECOVERY, System.currentTimeMillis())
                .apply()
        } catch (_: Exception) {
        }
    }

    companion object {
        const val KEY_LAST_BOOT_RECOVERY = "last_boot_recovery"
    }
}
