package com.recompsavesync.ui

import android.content.Context
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.recompsavesync.R
import com.recompsavesync.sync.LocaleHelper
import com.recompsavesync.sync.ThemeHelper

/** Casca comum das telas: tema normal antes do conteudo, borda a
 *  borda sem barra preta (icones da barra de status escuros no
 *  Claro e claros no Escuro e no OLED), barra inteligente ou
 *  trilho de tablet e voltar navegando dentro do app. */
abstract class BaseActivity : AppCompatActivity() {

    open val navDest: NavDest? = null
    open val navSecondary: Boolean = false

    /** Aba destacada quando difere da tela (Inicio x Meus jogos na
     *  mesma MainActivity). Null usa navDest. */
    var navActiveOverride: NavDest? = null
    val navActive: NavDest? get() = navActiveOverride ?: navDest

    var lastNavState: NavState? = null
    var navView: View? = null
        private set
    private var navRail: Boolean = false
    private var rootFrame: FrameLayout? = null
    private var contentWrap: FrameLayout? = null
    private var lastInsets: WindowInsetsCompat? = null
    private val handler = Handler(Looper.getMainLooper())
    private val navTicker = object : Runnable {
        override fun run() {
            try { AppNav.refresh(this@BaseActivity) } catch (_: Exception) { }
            handler.postDelayed(this, 5_000)
        }
    }

    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(LocaleHelper.wrap(newBase))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        ThemeHelper.applyTo(this)
        super.onCreate(savedInstanceState)
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                if (onBackCustom()) return
                val dest = navDest
                when {
                    this@BaseActivity is MainActivity -> finish()
                    dest != null && dest != NavDest.HOME && !navSecondary ->
                        AppNav.navigate(this@BaseActivity, NavDest.HOME)
                    else -> finish()
                }
            }
        })
    }

    /** Camada interna do voltar (busca, folha, pasta). true = tratou. */
    open fun onBackCustom(): Boolean = false
    open fun onNavReselect() { }

    fun isTabletWidth(): Boolean =
        resources.configuration.screenWidthDp >= 600

    fun gridColumns(): Int = when {
        resources.configuration.screenWidthDp >= 840 -> 3
        resources.configuration.screenWidthDp >= 600 -> 2
        else -> 1
    }

    override fun setContentView(layoutResID: Int) {
        val content = LayoutInflater.from(this).inflate(layoutResID, null)
        setContentView(content)
    }

    override fun setContentView(view: View) {
        val root = FrameLayout(this)
        if (ThemeHelper.isGlass(this)) {
            // Liquid Glass: gradiente verde, azul e roxo desfocado
            // atras de tudo; os cartoes translucidos leem como vidro.
            root.setBackgroundColor(0xFFE8EFFF.toInt())
            root.addView(
                GlassBackground(this),
                FrameLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.MATCH_PARENT,
                ),
            )
        } else {
            root.setBackgroundColor(ThemeHelper.color(this, R.attr.appBg))
        }
        val wrap = FrameLayout(this)
        wrap.addView(view, FrameLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        root.addView(wrap, FrameLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        rootFrame = root
        contentWrap = wrap
        super.setContentView(root)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        val controller = WindowInsetsControllerCompat(window, root)
        val lightBars = ThemeHelper.isLight(this)
        controller.isAppearanceLightStatusBars = lightBars
        controller.isAppearanceLightNavigationBars = lightBars
        ViewCompat.setOnApplyWindowInsetsListener(root) { _, insets ->
            lastInsets = insets
            applyInsets(insets)
            insets
        }
        ViewCompat.requestApplyInsets(root)
        AppNav.bind(this)
    }

    fun setNavView(view: View?, rail: Boolean) {
        val root = rootFrame ?: return
        navView?.let { root.removeView(it) }
        navView = view
        navRail = rail
        if (view != null) root.addView(view)
        lastInsets?.let { applyInsets(it) }
    }

    private fun applyInsets(insets: WindowInsetsCompat) {
        val bars = insets.getInsets(
            WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
        val ime = insets.getInsets(WindowInsetsCompat.Type.ime())
        val wrap = contentWrap ?: return
        val navSpace = when {
            navView == null -> 0
            navRail -> dp(124)
            else -> dp(96)
        }
        wrap.setPadding(
            bars.left + if (navRail && navView != null) navSpace else 0,
            bars.top,
            bars.right,
            maxOf(bars.bottom, ime.bottom) + if (!navRail) navSpace else 0,
        )
        navView?.let { nav ->
            val lp = nav.layoutParams as? FrameLayout.LayoutParams ?: return@let
            if (navRail) lp.leftMargin = bars.left + dp(14)
            else lp.bottomMargin = bars.bottom + dp(14)
            nav.layoutParams = lp
        }
    }

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()

    override fun onResume() {
        super.onResume()
        try { AppNav.refresh(this) } catch (_: Exception) { }
        handler.removeCallbacks(navTicker)
        handler.postDelayed(navTicker, 5_000)
    }

    override fun onPause() {
        handler.removeCallbacks(navTicker)
        super.onPause()
    }
}
