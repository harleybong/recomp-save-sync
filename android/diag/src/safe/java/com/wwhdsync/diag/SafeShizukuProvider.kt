package com.wwhdsync.diag

import rikka.shizuku.ShizukuProvider

/** Igual ao SafeShizukuProvider do app completo (0.1.3):
 *  onCreate() que NUNCA chama super.onCreate(), por isso o
 *  Sui.init() do provider original nunca corre. A entrega do
 *  binder (call getBinder/sendBinder) e o attachInfo são herdados. */
class SafeShizukuProvider : ShizukuProvider() {
    override fun onCreate(): Boolean {
        return true
    }
}
