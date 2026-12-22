package com.recompsavesync.ui

import android.util.TypedValue
import android.view.Gravity
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import com.recompsavesync.R

/** Todo painel sobreposto tem X visível para fechar (3.0.2,
 *  regra para todos os apps): título à esquerda, X no canto
 *  superior direito com descrição acessível Fechar nos três
 *  idiomas, sem depender só de voltar ou clicar fora. Fechar
 *  usa a animação de diálogo do sistema, fade curto. */
fun AlertDialog.Builder.showWithClose(title: CharSequence?): AlertDialog {
    val ctx = context
    val density = ctx.resources.displayMetrics.density
    fun dp(value: Int): Int = (value * density).toInt()
    val header = LinearLayout(ctx).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(24), dp(16), dp(12), dp(4))
    }
    header.addView(
        TextView(ctx).apply {
            text = title ?: ""
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 20f)
            setTypeface(typeface, android.graphics.Typeface.BOLD)
        },
        LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
    )
    lateinit var dialog: AlertDialog
    val close = TextView(ctx).apply {
        text = "✕"
        setTextSize(TypedValue.COMPLEX_UNIT_SP, 18f)
        gravity = Gravity.CENTER
        contentDescription = ctx.getString(R.string.dialog_close)
        setPadding(dp(12), dp(8), dp(12), dp(8))
        val out = TypedValue()
        ctx.theme.resolveAttribute(
            android.R.attr.selectableItemBackgroundBorderless, out, true,
        )
        setBackgroundResource(out.resourceId)
        isClickable = true
        isFocusable = true
        setOnClickListener { dialog.dismiss() }
    }
    header.addView(
        close,
        LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT,
        ),
    )
    setCustomTitle(header)
    dialog = create()
    dialog.window?.setWindowAnimations(android.R.style.Animation_Dialog)
    dialog.show()
    return dialog
}

fun AlertDialog.Builder.showWithClose(titleRes: Int): AlertDialog =
    showWithClose(context.getString(titleRes))
