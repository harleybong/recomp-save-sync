package com.recompsavesync

import android.app.Application
import android.content.Context
import com.recompsavesync.sync.AppStrings
import com.recompsavesync.sync.CrashLog
import com.recompsavesync.sync.DailySyncScheduler
import com.recompsavesync.sync.DiscoveryScheduler
import com.recompsavesync.sync.LocaleHelper
import com.recompsavesync.sync.ThemeHelper
import rikka.shizuku.ShizukuProvider

/** Application do app — só instala o registro de crashes.
 *
 *  Não há inicialização de Shizuku, serviço ou rede aqui: nada que
 *  possa lançar exceção antes da primeira tela. O único trabalho é
 *  instalar o handler global de erros sem tratamento (que grava o
 *  stack trace num arquivo) e iniciar o registro persistente.
 *
 *  0.1.2 — duas mudanças no arranque, depois de o app continuar a
 *  fechar ao abrir na 0.1.1 (Galaxy S25+, Android 17), sem deixar
 *  nenhum crash-log:
 *  1. O handler é instalado em attachBaseContext(), NÃO só no
 *     onCreate(). Os ContentProviders (ShizukuProvider e o
 *     androidx.startup) correm ANTES do Application.onCreate() —
 *     um crash neles matava o app antes de o handler existir e
 *     antes de qualquer UI, sem deixar rasto. attachBaseContext()
 *     corre antes dos providers, por isso o handler já lá está
 *     quando eles arrancam.
 *  2. A inicialização automática do Sui é desligada aqui. O
 *     ShizukuProvider.onCreate() chamava Sui.init(), que faz
 *     reflection em APIs escondidas (android.os.ServiceManager)
 *     e um transact Binder com código mágico — o caminho mais
 *     arriscado do arranque e que só serve ao modo Sui (root).
 *     O Harley usa o app Shizuku (fork thedjchi), onde o binder
 *     chega pelo provider (call "getBinder"), por isso desligar
 *     o Sui não tira nada ao sync — e tira o Sui do arranque.
 *  0.1.3 — o provider original foi substituído no manifest por
 *  `shizuku.SafeShizukuProvider`, cuja `onCreate()` nunca chama o
 *  `Sui.init()` (ver esse arquivo): mesmo que este
 *  `disableAutomaticSuiInitialization()` não corra a tempo num
 *  aparelho/OEM qualquer, o Sui nunca é inicializado. O disable
 *  aqui fica como segunda camada de proteção.
 */
class RecompApp : Application() {
    override fun attachBaseContext(base: Context?) {
        super.attachBaseContext(
            if (base == null) base else LocaleHelper.wrap(base))
        try {
            // Tem de ser aqui: os providers ainda não arrancaram.
            ShizukuProvider.disableAutomaticSuiInitialization()
        } catch (_: Exception) {
        }
        try {
            CrashLog.init(this)
            CrashLog.installUncaughtHandler()
        } catch (_: Exception) {
            // Nem o registro pode derrubar a abertura do app.
        }
    }

    override fun onCreate() {
        super.onCreate()
        AppStrings.init(this)
        try {
            CrashLog.init(this)
            CrashLog.installUncaughtHandler()
            CrashLog.append("App iniciado (v${BuildConfig.VERSION_NAME}).")
        } catch (_: Exception) {
            // Nem o registro pode derrubar a abertura do app.
        }
        // Tema (1.1.0): escuro por padrão — ver ThemeHelper.
        try {
            ThemeHelper.apply(this)
        } catch (_: Exception) {
        }
        // Recuperação (1.1.0): qualquer arranque do processo —
        // inclusive depois de um crash ou do BootReceiver — volta
        // a garantir os trabalhos periódicos (o WorkManager
        // persiste-os, mas o reagendamento aqui cobre o caso de
        // terem sido cancelados). Sem isto, o sync diário e a
        // descoberta periódica só voltavam quando o app abria.
        try {
            DailySyncScheduler.ensureScheduled(this)
        } catch (_: Exception) {
        }
        try {
            DiscoveryScheduler.ensureScheduled(this)
        } catch (_: Exception) {
        }
    }
}
