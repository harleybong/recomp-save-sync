package com.recompsavesync.sync

import android.content.Context
import androidx.appcompat.app.AppCompatDelegate
import com.recompsavesync.ui.MainActivity

/** Tema claro/escuro (1.1.0).
 *
 *  O tema escuro é o PADRÃO (inspirado no painel do OpenStreamMS
 *  v2.3.2 — fundo escuro, cartões com status bem visível); o
 *  utilizador pode mudar para claro ou "sistema" em Configurações.
 *  Aplicado no arranque (RecompApp) e sempre que a opção muda.
 */
object ThemeHelper {

    const val THEME_DARK = "dark"
    const val THEME_LIGHT = "light"
    const val THEME_SYSTEM = "system"

    private const val KEY = "theme"

    fun current(ctx: Context): String =
        MainActivity.prefs(ctx).getString(KEY, THEME_DARK) ?: THEME_DARK

    fun set(ctx: Context, mode: String) {
        MainActivity.prefs(ctx).edit().putString(KEY, mode).apply()
        apply(ctx)
    }

    fun apply(ctx: Context) {
        AppCompatDelegate.setDefaultNightMode(
            when (current(ctx)) {
                THEME_LIGHT -> AppCompatDelegate.MODE_NIGHT_NO
                THEME_SYSTEM -> AppCompatDelegate.MODE_NIGHT_FOLLOW_SYSTEM
                else -> AppCompatDelegate.MODE_NIGHT_YES
            },
        )
    }
}
