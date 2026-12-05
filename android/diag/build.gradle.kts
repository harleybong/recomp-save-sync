plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.wwhdsync.diag"
    compileSdk = 34

    defaultConfig {
        applicationId = "com.wwhdsync"
        minSdk = 26
        targetSdk = 34
        versionCode = 1
        versionName = "diag"
    }

    buildFeatures {
        buildConfig = true
    }

    flavorDimensions += "tipo"
    productFlavors {
        create("minimo") {
            dimension = "tipo"
            versionNameSuffix = "-minimo"
        }
        create("shizuku") {
            dimension = "tipo"
            versionNameSuffix = "-shizuku"
        }
        // v2: mínimo + Shizuku + provider original, MAS com o
        // disableAutomaticSuiInitialization() em attachBaseContext
        // (igual à 0.1.2 do app completo). Testa se só o disable
        // já chega para abrir na API 37.
        create("v2") {
            dimension = "tipo"
            versionNameSuffix = "-v2"
        }
        // safe: mínimo + Shizuku + SafeShizukuProvider (onCreate
        // que nunca corre o Sui.init()). É o fix da 0.1.3.
        create("safe") {
            dimension = "tipo"
            versionNameSuffix = "-seguro"
        }
        // noprovider: mínimo + API do Shizuku, SEM nenhum provider
        // no manifest. Testa se a biblioteca carrega sem provider
        // (o binder nunca chegaria por aqui — só para isolar).
        create("noprovider") {
            dimension = "tipo"
            versionNameSuffix = "-sem-provider"
        }
    }

    buildTypes {
        release { isMinifyEnabled = false }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
}

dependencies {
    // Só os flavors com Shizuku levam a biblioteca cliente.
    // O flavor "minimo" não tem NENHUMA dependência externa.
    "shizukuImplementation"("dev.rikka.shizuku:api:13.1.5")
    "shizukuImplementation"("dev.rikka.shizuku:provider:13.1.5")
    "v2Implementation"("dev.rikka.shizuku:api:13.1.5")
    "v2Implementation"("dev.rikka.shizuku:provider:13.1.5")
    "safeImplementation"("dev.rikka.shizuku:api:13.1.5")
    "safeImplementation"("dev.rikka.shizuku:provider:13.1.5")
    // noprovider: só a API, sem o artefato do provider.
    "noproviderImplementation"("dev.rikka.shizuku:api:13.1.5")
}
