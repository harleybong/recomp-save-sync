# Regras do R8 (release com minify e shrinkResources).
# Cada keep tem motivo auditado; o resto pode encolher e ofuscar.

# Shizuku: a biblioteca cliente e o provider sao chamados pelo app
# gerenciador do Shizuku por nome e binder; a AAR nao traz regras
# de consumidor suficientes para garantir os nomes.
-keep class rikka.shizuku.** { *; }
-keep class moe.shizuku.** { *; }
-keep class com.recompsavesync.shizuku.SafeShizukuProvider { *; }

# AIDL e UserService do Shizuku: o servidor Shizuku instancia
# ShellUserService pelo nome da classe, noutro processo, e tenta
# primeiro o construtor com Context. Nome e construtores intactos.
-keep class com.recompsavesync.shell.** { *; }

# JNI do nucleo Rust: as funcoes nativas chamam
# Java_com_recompsavesync_sync_RustCore_* pelo nome exato.
-keep class com.recompsavesync.sync.RustCore { *; }

# WorkManager: o nome da classe do worker fica gravado na base de
# trabalhos pendentes. Renomear quebraria o trabalho ja agendado
# por versoes anteriores sem ofuscacao, no ato da atualizacao.
-keep class com.recompsavesync.sync.DailySyncWorker { *; }
-keep class com.recompsavesync.sync.DiscoveryWorker { *; }
-keep class * extends androidx.work.ListenableWorker {
    <init>(android.content.Context, androidx.work.WorkerParameters);
}

# Coil: carrega capas por reflexao interna e servicos; manter a
# API publica usada e os inicializadores.
-keep class coil.** { *; }
-keep class coil3.** { *; }
-dontwarn coil.**
-dontwarn coil3.**

# Baseline Profile: o ProfileInstaller entra por provider no
# manifesto e le o perfil empacotado; nome intacto.
-keep class androidx.profileinstaller.** { *; }

# Atributos para pilhas legiveis no Registro de erros.
-keepattributes SourceFile,LineNumberTable
-renamesourcefileattribute SourceFile
