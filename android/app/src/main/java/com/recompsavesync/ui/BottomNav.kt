package com.recompsavesync.ui

import android.content.Intent
import android.net.Uri
import android.content.res.ColorStateList
import android.widget.Button
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import com.recompsavesync.R

/** Barra flutuante de navegação (1.1.7): pílula fixa embaixo,
 *  estilo Instagram — Início, Ligação, Configurações e Log.
 *
 *  As telas principais incluem `R.layout.bottom_nav` e chamam
 *  `bind(this, Tab.X)` no onCreate. A aba ativa ganha o destaque
 *  arredondado e a cor de destaque; tocar noutra aba traz a tela
 *  dela para a frente (sem duplicar na pilha) e sem animação.
 */
object BottomNav {

    enum class Tab { HOME, CONNECTION, SETTINGS, LOG }

    fun bind(activity: AppCompatActivity, current: Tab) {
        val items = listOf(
            Triple(Tab.HOME, R.id.navHome, MainActivity::class.java),
            Triple(Tab.CONNECTION, R.id.navConnection, ConnectionActivity::class.java),
            Triple(Tab.SETTINGS, R.id.navSettings, SettingsActivity::class.java),
            Triple(Tab.LOG, R.id.navLog, LogActivity::class.java),
        )
        val iconIds = mapOf(
            Tab.HOME to R.id.ivNavHome,
            Tab.CONNECTION to R.id.ivNavConnection,
            Tab.SETTINGS to R.id.ivNavSettings,
            Tab.LOG to R.id.ivNavLog,
        )
        val labelIds = mapOf(
            Tab.HOME to R.id.tvNavHome,
            Tab.CONNECTION to R.id.tvNavConnection,
            Tab.SETTINGS to R.id.tvNavSettings,
            Tab.LOG to R.id.tvNavLog,
        )
        val activeColor = ContextCompat.getColor(activity, R.color.accent)
        val mutedColor = ContextCompat.getColor(activity, R.color.muted)
        for ((tab, itemId, target) in items) {
            val item = activity.findViewById<LinearLayout>(itemId) ?: continue
            val icon = activity.findViewById<ImageView>(iconIds.getValue(tab))
            val label = activity.findViewById<TextView>(labelIds.getValue(tab))
            if (tab == current) {
                item.setBackgroundResource(R.drawable.bottom_nav_active)
                icon.imageTintList = ColorStateList.valueOf(activeColor)
                label.setTextColor(activeColor)
            } else {
                item.background = null
                icon.imageTintList = ColorStateList.valueOf(mutedColor)
                label.setTextColor(mutedColor)
                item.setOnClickListener {
                    val intent = Intent(activity, target).apply {
                        addFlags(Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
                    }
                    activity.startActivity(intent)
                    activity.overridePendingTransition(0, 0)
                }
            }
        }
        // Botão flutuante de apoio (1.1.11): abre o Ko-fi.
        activity.findViewById<Button>(R.id.btnSupportFloat)?.setOnClickListener {
            val intent = Intent(
                Intent.ACTION_VIEW,
                Uri.parse("https://ko-fi.com/harleynascimento"),
            )
            activity.startActivity(intent)
        }
    }
}
