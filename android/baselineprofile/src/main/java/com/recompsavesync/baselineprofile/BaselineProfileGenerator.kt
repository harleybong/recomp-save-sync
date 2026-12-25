package com.recompsavesync.baselineprofile

import androidx.benchmark.macro.junit4.BaselineProfileRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.uiautomator.By
import androidx.test.uiautomator.Until
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Caminhos quentes do perfil: abertura da home e as abas da barra
 *  (Ligacao, Ajustes e volta ao Inicio), nos rotulos dos tres
 *  idiomas. Sem par configurado a barra mostra Ligacao, Meus jogos
 *  e Ajustes; o gerador toca no que existir e nunca falha por uma
 *  aba ausente. */
@RunWith(AndroidJUnit4::class)
class BaselineProfileGenerator {

    @get:Rule
    val rule = BaselineProfileRule()

    @Test
    fun generate() {
        rule.collect(
            packageName = "com.recompsavesync",
            includeInStartupProfile = true,
        ) {
            pressHome()
            startActivityAndWait()
            device.waitForIdle()
            // Ajustes, Ligacao e Inicio, na ordem da barra.
            tapNav(listOf("Ajustes", "Settings"))
            tapNav(listOf("Ligação", "Connection", "Conexión"))
            tapNav(listOf("Início", "Home", "Inicio", "Meus jogos", "My games", "Mis juegos"))
            device.waitForIdle()
        }
    }

    private fun androidx.benchmark.macro.MacrobenchmarkScope.tapNav(
        labels: List<String>,
    ) {
        for (label in labels) {
            val item = device.wait(
                Until.findObject(By.desc(label)), 1_500,
            ) ?: device.findObject(By.text(label))
            if (item != null) {
                item.click()
                device.waitForIdle()
                return
            }
        }
    }
}
