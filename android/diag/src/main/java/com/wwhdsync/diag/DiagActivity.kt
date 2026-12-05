package com.wwhdsync.diag

import android.app.Activity
import android.os.Build
import android.os.Bundle
import android.widget.TextView
import java.io.File

/** Atividade de diagnóstico — a mais simples possível.
 *
 *  Sem AppCompat, sem Application própria, sem serviço (no flavor
 *  "minimo"). Só um TextView. Se esta tela aparecer no celular, o
 *  problema NÃO está na base do app (pacote, tema, targetSdk,
 *  instalação) — está em algo que o app completo tem a mais
 *  (provider do Shizuku, AppCompat/startup, serviço).
 *  Também grava um arquivo de prova em Android/data/com.wwhdsync/files/.
 *
 *  O `pingBinder` é lido por reflection para o flavor "minimo"
 *  (sem dependência do Shizuku) compilar na mesma: nos flavors
 *  com Shizuku ele mostra se o binder já chegou.
 */
class DiagActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val flavor = BuildConfig.FLAVOR
        val ping = try {
            val c = Class.forName("rikka.shizuku.Shizuku")
            c.getMethod("pingBinder").invoke(null)?.toString() ?: "null"
        } catch (e: Exception) {
            "indisponivel (${e.javaClass.simpleName})"
        }
        val text = "Teste OK — diagnostico $flavor\n" +
            "Android API: ${Build.VERSION.SDK_INT} (SDK ${Build.VERSION.RELEASE})\n" +
            "Aparelho: ${Build.MANUFACTURER} ${Build.MODEL}\n" +
            "targetSdk: ${applicationInfo.targetSdkVersion}\n" +
            "Shizuku pingBinder: $ping"
        val tv = TextView(this).apply {
            this.text = text
            textSize = 20f
            setPadding(48, 96, 48, 48)
        }
        setContentView(tv)
        try {
            val dir = getExternalFilesDir(null)
            dir?.mkdirs()
            File(dir, "diag-$flavor-ok.txt").writeText(
                "$text\nAberto em: ${System.currentTimeMillis()}\n")
        } catch (_: Exception) {
        }
    }
}
