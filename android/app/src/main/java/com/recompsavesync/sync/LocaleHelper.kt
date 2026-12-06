package com.recompsavesync.sync

import android.content.Context
import android.content.res.Configuration
import com.recompsavesync.ui.MainActivity
import java.util.Locale

/** Idioma do app (1.1.0).
 *
 *  Por padrão segue o idioma do sistema; o utilizador pode escolher
 *  outro em Configurações. Português continua a ser o padrão quando
 *  o sistema não está num idioma suportado (os recursos em
 *  `values/` são em português).
 *
 *  Uso: cada Activity chama `LocaleHelper.wrap(base)` no seu
 *  `attachBaseContext()`, e o RecompApp faz o mesmo — assim o
 *  idioma escolhido vale desde o arranque, sem reiniciar o app
 *  (a Activity atual recria-se ao mudar a opção).
 */
object LocaleHelper {

    const val LANG_SYSTEM = "system"
    const val LANG_PT = "pt"
    const val LANG_EN = "en"
    const val LANG_ES = "es"

    val OPTIONS = listOf(LANG_SYSTEM, LANG_PT, LANG_EN, LANG_ES)

    private const val KEY = "language"

    fun current(ctx: Context): String =
        MainActivity.prefs(ctx).getString(KEY, LANG_SYSTEM) ?: LANG_SYSTEM

    fun set(ctx: Context, code: String) {
        MainActivity.prefs(ctx).edit().putString(KEY, code).apply()
    }

    /** Devolve um Context com o locale escolhido aplicado.
     *  "system" devolve o contexto como está. */
    fun wrap(base: Context): Context {
        val code = current(base)
        if (code == LANG_SYSTEM) return base
        val locale = when (code) {
            LANG_PT -> Locale("pt", "BR")
            LANG_EN -> Locale.ENGLISH
            LANG_ES -> Locale("es", "ES")
            else -> return base
        }
        Locale.setDefault(locale)
        val config = Configuration(base.resources.configuration)
        config.setLocale(locale)
        return base.createConfigurationContext(config)
    }
}
