package com.wwhdsync.diag

import android.app.Application
import android.content.Context
import rikka.shizuku.ShizukuProvider

/** Application só dos diagnósticos v2/safe: desliga a inicialização
 *  automática do Sui ANTES dos providers arrancarem (igual à 0.1.2
 *  do app completo). No flavor "safe" isto é só a segunda camada —
 *  o SafeShizukuProvider já nunca corre o Sui.init(). */
class DiagApp : Application() {
    override fun attachBaseContext(base: Context?) {
        super.attachBaseContext(base)
        try {
            ShizukuProvider.disableAutomaticSuiInitialization()
        } catch (_: Exception) {
        }
    }
}
