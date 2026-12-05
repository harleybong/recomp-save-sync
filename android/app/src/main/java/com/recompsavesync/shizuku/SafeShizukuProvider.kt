package com.recompsavesync.shizuku

import rikka.shizuku.ShizukuProvider

/** Provider do Shizuku à prova de crash no arranque (Android 17 / API 37).
 *
 *  O `ShizukuProvider` original (biblioteca cliente 13.1.5) chama
 *  `Sui.init()` no seu `onCreate()`, que corre ANTES do
 *  `Application.onCreate()` — e, no Galaxy S25+ do Harley (API 37),
 *  esse caminho mata o app antes de qualquer UI aparecer (o diagnóstico
 *  provou-o: o APK mínimo abre, o mínimo + provider original fecha).
 *
 *  Mecanismo (verificado no bytecode da biblioteca):
 *  `Sui.init()` -> `Sui.requestBinder()` ->
 *  `SystemServiceHelper.getSystemService("activity")`, que faz reflection
 *  em `android.os.ServiceManager.getService`. O campo `getService` é
 *  inicializado no `<clinit>` de `SystemServiceHelper` e só captura
 *  `ClassNotFoundException`/`NoSuchMethodException` — se o método
 *  escondido não existir / estiver bloqueado na API 37, o campo fica
 *  `null`. Depois, `getSystemService()` chama `getService.invoke(...)`
 *  SEM verificar null e só captura `IllegalAccessException` /
 *  `InvocationTargetException` — um `NullPointerException` escapa,
 *  sobe por `Sui.init()` -> `ShizukuProvider.onCreate()` e mata o
 *  processo antes do `Application`, sem deixar crash-log nem pasta.
 *
 *  Esta subclasse NUNCA corre esse caminho: o `onCreate()` aqui
 *  sobrescrito devolve `true` sem chamar `super.onCreate()`, por
 *  isso o `Sui.init()` nunca acontece — independentemente da ordem
 *  em que o `disableAutomaticSuiInitialization()` (ainda chamado no
 *  `RecompApp.attachBaseContext()`, por segurança) corra.
 *
 *  O que continua a funcionar (tudo herdado, sem tocar no Sui):
 *  - `attachInfo()` (herdado): marca este processo como o processo
 *    do provider e valida `exported=true` / `multiprocess=false`.
 *  - `call("getBinder"/"sendBinder")` (herdado): é por aqui que o
 *    binder do Shizuku chega do app gerenciador (fork thedjchi) e
 *    que o `Shizuku.pingBinder()` / `bindUserService()` funcionam.
 *    O `call()` só consulta `Sui.isSui()` (falso, porque o Sui
 *    nunca foi iniciado) e segue o caminho normal do Shizuku.
 *  O Sui só serve ao modo root (Magisk) — o Harley usa o app
 *  Shizuku via ADB sem fio, por isso nada se perde.
 */
class SafeShizukuProvider : ShizukuProvider() {
    override fun onCreate(): Boolean {
        // Nunca chamar super.onCreate(): é lá que vive o Sui.init().
        return true
    }
}
