package com.recompsavesync.sync

import android.content.Context

/** Contexto do app para camadas sem Context proprio (SyncEngine,
 *  ShizukuShell) devolverem erro ja no idioma escolhido. O
 *  Registro tecnico continua em portugues; so o texto que vira
 *  estado, Toast ou notificacao passa por aqui. */
object AppStrings {
    @Volatile private var appContext: Context? = null

    fun init(ctx: Context) {
        appContext = ctx.applicationContext
    }

    fun get(resId: Int, vararg args: Any): String {
        val ctx = appContext ?: return ""
        return try {
            LocaleHelper.wrap(ctx).getString(resId, *args)
        } catch (_: Exception) {
            ""
        }
    }
}
