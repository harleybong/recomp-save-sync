package com.recompsavesync.ui

import android.content.Intent
import android.net.Uri
import android.widget.Button
import androidx.appcompat.app.AppCompatActivity
import com.recompsavesync.R

/** Seção "Apoie o projeto" (1.1.10): no fim das 4 telas principais
 *  (Início, Ligação, Configurações e Log). O botão abre a página do
 *  Ko-fi no navegador. Sem o botão na tela, não faz nada. */
object SupportSection {
    private const val KOFI_URL = "https://ko-fi.com/harleynascimento"

    fun bind(activity: AppCompatActivity) {
        val btn = activity.findViewById<Button>(R.id.btnSupportKofi) ?: return
        btn.setOnClickListener {
            try {
                activity.startActivity(
                    Intent(Intent.ACTION_VIEW, Uri.parse(KOFI_URL)))
            } catch (_: Exception) {
            }
        }
    }
}
