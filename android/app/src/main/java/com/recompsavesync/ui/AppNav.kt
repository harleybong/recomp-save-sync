package com.recompsavesync.ui

import android.content.Context
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.transition.AutoTransition
import android.transition.TransitionManager
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.content.ContextCompat
import androidx.core.widget.TextViewCompat
import com.recompsavesync.R
import com.recompsavesync.sync.ForegroundCheck
import com.recompsavesync.sync.GameProfiles
import com.recompsavesync.sync.GameSyncState
import com.recompsavesync.sync.InitialSync
import com.recompsavesync.sync.SyncInProgress
import com.recompsavesync.sync.ThemeHelper

enum class NavDest { HOME, GAMES, CHOOSE, PAIR, HISTORY, OPTIONS }

data class NavState(
    val paired: Boolean,
    val gameRunning: Boolean,
    val syncing: Boolean,
    val awaiting: Boolean,
)

/** Barra inteligente por estado: Ligacao fica sempre visivel,
 *  pareado ou nao (correcao dele em 22/12/2026, a tela de ligacao
 *  nao pode ficar escondida). Pareado mostra Inicio, Meus jogos,
 *  Escolher jogo, Ligacao, Registro e Ajustes; sem par mostra so
 *  Ligacao, Meus jogos e Ajustes. A acao de sincronizar e o botao
 *  grande da home e some com jogo rodando (ver navSyncVisible). */
fun navItemsFor(state: NavState): List<NavDest> = if (!state.paired) {
    listOf(NavDest.PAIR, NavDest.GAMES, NavDest.OPTIONS)
} else {
    listOf(NavDest.HOME, NavDest.GAMES, NavDest.CHOOSE,
        NavDest.PAIR, NavDest.HISTORY, NavDest.OPTIONS)
}

fun navSyncVisible(state: NavState): Boolean =
    state.paired && !state.gameRunning

object NavContext {
    fun read(ctx: Context): NavState {
        val prefs = MainActivity.prefs(ctx)
        val paired = !prefs.getString("pc_ip", "").isNullOrBlank()
        val games = try { GameProfiles.load(prefs) } catch (_: Exception) { emptyList() }
        val enabled = games.filter { it.enabled }
        val running = try {
            ForegroundCheck.anyForeground(
                ctx, enabled.map { it.androidPackage }.filter { it.isNotBlank() }.toSet())
        } catch (_: Exception) { false }
        val syncing = enabled.any {
            SyncInProgress.isRunning(it.gameId) ||
                GameSyncState.load(ctx, it.gameId).status == "syncing"
        }
        val awaiting = enabled.any {
            InitialSync.localStatus(ctx, it.gameId).state != InitialSync.DONE
        }
        return NavState(paired, running, syncing, awaiting)
    }
}

object AppNav {
    private val order = listOf(
        NavDest.HOME, NavDest.GAMES, NavDest.CHOOSE,
        NavDest.PAIR, NavDest.HISTORY, NavDest.OPTIONS)

    fun destClass(dest: NavDest): Class<*> = when (dest) {
        NavDest.HOME, NavDest.GAMES -> MainActivity::class.java
        NavDest.CHOOSE -> ChooseGameActivity::class.java
        NavDest.PAIR -> ConnectionActivity::class.java
        NavDest.HISTORY -> LogActivity::class.java
        NavDest.OPTIONS -> SettingsActivity::class.java
    }

    fun navigate(activity: BaseActivity, dest: NavDest) {
        // Inicio e Meus jogos vivem na mesma tela: rola e destaca.
        if (activity is MainActivity &&
            (dest == NavDest.HOME || dest == NavDest.GAMES)) {
            if (dest == activity.navActive) activity.onNavReselect()
            else activity.showSection(dest)
            return
        }
        val current = activity.navActive
        if (dest == current && activity.javaClass == destClass(dest)) {
            activity.onNavReselect()
            return
        }
        val forward = order.indexOf(dest) >= order.indexOf(current ?: NavDest.HOME)
        val intent = Intent(activity, destClass(dest))
            .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        if (dest == NavDest.GAMES) {
            intent.putExtra(MainActivity.EXTRA_SCROLL_GAMES, true)
        }
        activity.startActivity(intent)
        if (forward) activity.overridePendingTransition(R.anim.slide_in_right, R.anim.slide_out_left)
        else activity.overridePendingTransition(R.anim.slide_in_left, R.anim.slide_out_right)
    }

    fun refresh(activity: BaseActivity) {
        val state = NavContext.read(activity)
        if (state == activity.lastNavState && activity.navView != null) return
        activity.lastNavState = state
        bind(activity, state)
    }

    /** Redesenha a barra na hora (troca Inicio x Meus jogos). */
    fun rebind(activity: BaseActivity) {
        activity.lastNavState = NavContext.read(activity)
        bind(activity, activity.lastNavState!!)
    }

    fun bind(activity: BaseActivity, state: NavState = NavContext.read(activity)) {
        val tablet = activity.isTabletWidth()
        if (activity.navSecondary && !tablet) {
            activity.setNavView(null, rail = false)
            return
        }
        val rail = tablet
        val glass = ThemeHelper.isGlass(activity)
        val bar = LinearLayout(activity).apply {
            orientation = if (rail) LinearLayout.VERTICAL else LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
            background = ContextCompat.getDrawable(activity, R.drawable.bottom_nav_background)
            if (glass && !rail) {
                // Capsula flutuante da previa: respiro 10 por 6.
                setPadding(dp(activity, 10), dp(activity, 6),
                    dp(activity, 10), dp(activity, 6))
            } else {
                val pad = dp(activity, 6)
                setPadding(pad, pad, pad, pad)
            }
            elevation = dp(activity, 6).toFloat()
        }
        for (dest in navItemsFor(state)) {
            bar.addView(itemView(activity, dest, state, rail))
        }
        val lp = FrameLayout.LayoutParams(
            if (rail) dp(activity, 92) else ViewGroup.LayoutParams.MATCH_PARENT,
            if (rail) ViewGroup.LayoutParams.WRAP_CONTENT else dp(activity, 68),
        ).apply {
            gravity = if (rail) Gravity.START or Gravity.CENTER_VERTICAL
            else Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
            val m = dp(activity, 14)
            setMargins(m, m, m, m)
        }
        bar.layoutParams = lp
        val old = activity.navView
        activity.setNavView(bar, rail)
        if (old != null) {
            // Animacao de contexto: itens entram com alfa e subida leve.
            bar.alpha = 0.4f
            bar.translationY = if (rail) 0f else dp(activity, 10).toFloat()
            bar.animate().alpha(1f).translationY(0f).setDuration(230).start()
            (bar.parent as? ViewGroup)?.let {
                TransitionManager.beginDelayedTransition(it, AutoTransition().setDuration(230))
            }
        }
    }

    private fun itemView(
        activity: BaseActivity, dest: NavDest, state: NavState, rail: Boolean,
    ): View {
        val active = dest == activity.navActive
        val accent = ThemeHelper.color(activity, R.attr.appAccent)
        val muted = ThemeHelper.color(activity, R.attr.appMuted)
        val labelRes = when (dest) {
            NavDest.HOME -> R.string.nav_home
            NavDest.GAMES -> R.string.nav_games
            NavDest.CHOOSE -> R.string.nav_choose
            NavDest.PAIR -> R.string.nav_pair
            NavDest.HISTORY -> R.string.nav_history
            NavDest.OPTIONS -> R.string.nav_options
        }
        val iconRes = when (dest) {
            NavDest.HOME -> R.drawable.ic_nav_home
            NavDest.GAMES -> R.drawable.ic_nav_games
            NavDest.CHOOSE -> R.drawable.ic_nav_choose
            NavDest.PAIR -> R.drawable.ic_nav_pair
            NavDest.HISTORY -> R.drawable.ic_nav_history
            NavDest.OPTIONS -> R.drawable.ic_nav_options
        }
        val item = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            isClickable = true
            isFocusable = true
            contentDescription = activity.getString(labelRes) +
                if (dest == NavDest.GAMES && state.awaiting)
                    ". " + activity.getString(R.string.nav_attention_desc) else ""
            if (active) {
                background = ContextCompat.getDrawable(activity, R.drawable.bottom_nav_active)
                isSelected = true
            }
            setPadding(dp(activity, 2), dp(activity, 6),
                dp(activity, 2), dp(activity, 6))
            layoutParams = LinearLayout.LayoutParams(
                if (rail) ViewGroup.LayoutParams.MATCH_PARENT else 0,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                if (rail) 0f else 1f,
            )
        }
        val icon = ImageView(activity).apply {
            setImageResource(iconRes)
            imageTintList = ColorStateList.valueOf(if (active) accent else muted)
            val iconDp = if (ThemeHelper.isGlass(activity)) 18 else 22
            layoutParams = LinearLayout.LayoutParams(
                dp(activity, iconDp), dp(activity, iconDp))
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
        val label = TextView(activity).apply {
            text = activity.getString(labelRes)
            textSize = 11f
            gravity = Gravity.CENTER
            maxLines = if (rail) 2 else 1
            setTextColor(if (active) accent else muted)
            if (active) setTypeface(typeface, Typeface.BOLD)
            if (!rail) {
                // Rotulo longo (Escolher jogo) encolhe em vez de cortar.
                TextViewCompat.setAutoSizeTextTypeUniformWithConfiguration(
                    this, 9, 11, 1, TypedValue.COMPLEX_UNIT_SP)
            }
        }
        item.addView(icon)
        item.addView(label)
        if (dest == NavDest.GAMES && state.awaiting) {
            val dot = TextView(activity).apply {
                text = "●"
                textSize = 8f
                setTextColor(ThemeHelper.color(activity, R.attr.appWarn))
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
            item.addView(dot)
        }
        item.setOnClickListener { navigate(activity, dest) }
        return item
    }

    private fun dp(ctx: Context, v: Int): Int =
        (v * ctx.resources.displayMetrics.density).toInt()
}
