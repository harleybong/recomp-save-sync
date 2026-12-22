package com.recompsavesync.sync

import android.app.Activity
import android.content.Context
import android.util.TypedValue
import androidx.appcompat.app.AppCompatDelegate
import com.recompsavesync.R
import com.recompsavesync.ui.MainActivity

/** Temas normais da previa aprovada: Claro (padrao), Escuro e OLED,
 *  por atributo de tema (res/values/themes.xml). O modo noturno do
 *  AppCompat acompanha o tema para dialogos e menus nascerem no
 *  mesmo tom.
 *  Migracao dos temas antigos: "sunset84" e "light" viram Claro,
 *  "arcade" e "dark" viram Escuro, "crt" vira OLED; qualquer outro
 *  valor, incluindo "system" e ausencia, vira Claro. Gravado na
 *  primeira leitura. */
object ThemeHelper {
    const val THEME_LIGHT = "light"
    const val THEME_DARK = "dark"
    const val THEME_OLED = "oled"
    private const val KEY = "theme"

    fun migrate(raw: String?): String = when (raw) {
        THEME_LIGHT, "sunset84" -> THEME_LIGHT
        THEME_DARK, "arcade" -> THEME_DARK
        THEME_OLED, "crt" -> THEME_OLED
        else -> THEME_LIGHT
    }

    fun current(ctx: Context): String {
        val prefs = MainActivity.prefs(ctx)
        val raw = prefs.getString(KEY, THEME_LIGHT)
        val migrated = migrate(raw)
        if (migrated != raw) prefs.edit().putString(KEY, migrated).apply()
        return migrated
    }

    fun set(ctx: Context, mode: String) {
        MainActivity.prefs(ctx).edit().putString(KEY, migrate(mode)).apply()
        apply(ctx)
    }

    fun apply(ctx: Context) {
        AppCompatDelegate.setDefaultNightMode(
            if (current(ctx) == THEME_LIGHT) AppCompatDelegate.MODE_NIGHT_NO
            else AppCompatDelegate.MODE_NIGHT_YES,
        )
    }

    fun applyTo(activity: Activity) {
        apply(activity)
        activity.setTheme(
            when (current(activity)) {
                THEME_DARK -> R.style.Theme_Recomp_Dark
                THEME_OLED -> R.style.Theme_Recomp_Oled
                else -> R.style.Theme_Recomp_Light
            },
        )
    }

    fun isLight(ctx: Context): Boolean = current(ctx) == THEME_LIGHT

    fun color(ctx: Context, attr: Int): Int {
        val tv = TypedValue()
        return if (ctx.theme.resolveAttribute(attr, tv, true)) tv.data else 0
    }
}
