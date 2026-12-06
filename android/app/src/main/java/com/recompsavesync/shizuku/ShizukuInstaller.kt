package com.recompsavesync.shizuku

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import com.recompsavesync.sync.ApkInstaller
import com.recompsavesync.sync.LogStore

/** Shizuku embutido (1.1.0).
 *
 *  O APK do Shizuku (fork thedjchi v13.7.0, o mesmo que o Harley já
 *  usa) vai dentro deste app como asset
 *  (`assets/shizuku-v13.7.0-thedjchi.apk`), para a tela de Ligação
 *  oferecer "Instalar Shizuku" com um toque quando ele não está
 *  instalado — sem o utilizador ter de procurar o APK na internet.
 *
 *  O Shizuku continua a ser um APP SEPARADO: é ele que detém a
 *  permissão de shell via depuração sem fio, e nenhum app sem root
 *  consegue fundir isso dentro de si. Depois de instalado, o
 *  utilizador ainda precisa de o abrir e iniciar (depuração sem
 *  fios) e de conceder a permissão a este app — a tela de Ligação
 *  guia esses passos.
 */
object ShizukuInstaller {

    /** Asset com o APK do Shizuku (fork thedjchi v13.7.0).
     *  SHA-256 verificado ao copiar:
     *  6ea6dee65d5ddc626b6b75b2c2f67f8cc547fa47d7b437e6892639c37eaffe43 */
    const val SHIZUKU_ASSET = "shizuku-v13.7.0-thedjchi.apk"

    /** Pacote do Shizuku oficial. */
    const val PKG_OFFICIAL = "rikka.shizuku"

    /** Pacote do fork thedjchi — é o que o APK embutido instala. */
    const val PKG_FORK = "moe.shizuku.privileged.api"

    /** O Shizuku está instalado (oficial ou fork)? Nunca lança exceção. */
    fun isInstalled(ctx: Context): Boolean =
        isPackageInstalled(ctx, PKG_OFFICIAL) || isPackageInstalled(ctx, PKG_FORK)

    private fun isPackageInstalled(ctx: Context, pkg: String): Boolean = try {
        ctx.packageManager.getPackageInfo(pkg, 0)
        true
    } catch (_: PackageManager.NameNotFoundException) {
        false
    } catch (_: Exception) {
        false
    }

    /** Copia o APK embutido para o cache e abre o instalador do
     *  sistema. Devolve false se não deu para copiar nem abrir. */
    fun installFromAssets(activity: Activity): Boolean {
        val file = ApkInstaller.copyAssetToCache(
            activity, SHIZUKU_ASSET, SHIZUKU_ASSET)
        if (file == null) {
            LogStore.log("Shizuku: não consegui copiar o APK embutido.")
            return false
        }
        LogStore.log("Shizuku: a instalar o APK embutido (v13.7.0 thedjchi).")
        return ApkInstaller.installApk(activity, file)
    }

    /** Abre o app Shizuku (para iniciar e parear). False se não está instalado. */
    fun openShizuku(ctx: Context): Boolean {
        val pkg = when {
            isPackageInstalled(ctx, PKG_FORK) -> PKG_FORK
            isPackageInstalled(ctx, PKG_OFFICIAL) -> PKG_OFFICIAL
            else -> return false
        }
        return try {
            val intent = ctx.packageManager.getLaunchIntentForPackage(pkg)
                ?: return false
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            ctx.startActivity(intent)
            true
        } catch (_: Exception) {
            false
        }
    }
}
