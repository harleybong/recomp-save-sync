package com.recompsavesync.sync

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.widget.Toast
import androidx.core.content.FileProvider
import com.recompsavesync.R
import java.io.File

/** Instala um APK a partir de um arquivo local, pelo instalador do
 *  sistema (FileProvider + ACTION_VIEW).
 *
 *  Sem root NÃO há instalação silenciosa: o Android mostra sempre a
 *  tela de confirmação e o utilizador toca em "Instalar". É o mesmo
 *  caminho para o Shizuku embutido (ver ShizukuInstaller) e para a
 *  atualização do próprio app (ver UpdateChecker).
 *
 *  A partir do Android 8, instalar APKs de um app exige a permissão
 *  "instalar apps desconhecidos" desse app — se ainda não foi dada,
 *  abre-se a tela do sistema para a dar e o utilizador repete o
 *  toque depois.
 */
object ApkInstaller {

    /** Copia um asset para o cache (o instalador não lê assets). */
    fun copyAssetToCache(ctx: Context, assetName: String, outName: String): File? {
        return try {
            val out = File(ctx.cacheDir, outName)
            ctx.assets.open(assetName).use { input ->
                out.outputStream().use { output -> input.copyTo(output) }
            }
            out
        } catch (_: Exception) {
            null
        }
    }

    fun uriForFile(ctx: Context, file: File): Uri =
        FileProvider.getUriForFile(
            ctx, "${ctx.packageName}.fileprovider", file)

    /** Abre o instalador do sistema para `file`.
     *  Devolve false só quando nem deu para abrir (ex.: sem a
     *  permissão de instalar e o utilizador ainda não a deu — nesse
     *  caso abre-se a tela do sistema para a dar). */
    fun installApk(activity: Activity, file: File): Boolean {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
            !activity.packageManager.canRequestPackageInstalls()
        ) {
            Toast.makeText(activity, R.string.install_unknown_apps,
                Toast.LENGTH_LONG).show()
            try {
                activity.startActivity(
                    Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES).apply {
                        data = Uri.parse("package:${activity.packageName}")
                    })
            } catch (_: Exception) {
            }
            return false
        }
        return try {
            val uri = uriForFile(activity, file)
            val intent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, "application/vnd.android.package-archive")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            activity.startActivity(intent)
            true
        } catch (_: Exception) {
            false
        }
    }
}
