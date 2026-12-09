plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.recompsavesync"
    compileSdk = 34

    defaultConfig {
        applicationId = "com.recompsavesync"
        minSdk = 26
        targetSdk = 34
        versionCode = 22
        versionName = "1.1.11"
    }

    // Assinatura do APK final (release) — lida de propriedades do Gradle
    // (-Pkeystore.path=... ou gradle.properties) ou de variáveis de
    // ambiente (KEYSTORE_PATH, KEYSTORE_PASSWORD, KEY_ALIAS, KEY_PASSWORD).
    // No GitHub Actions essas variáveis vêm dos Secrets do repositório
    // (ver GITHUB.md, "APK final (release) — como assinar"). NENHUM
    // keystore ou senha vai para o Git — veja o .gitignore (*.jks).
    // Sem os dados de assinatura, o release sai NÃO ASSINADO (e o build
    // continua, com aviso) — nunca falha a compilação por causa disso.
    val keystorePath = (findProperty("keystore.path") as String?)
        ?: System.getenv("KEYSTORE_PATH")
    val keystorePassword = (findProperty("keystore.password") as String?)
        ?: System.getenv("KEYSTORE_PASSWORD")
    val keyAliasValue = (findProperty("key.alias") as String?)
        ?: System.getenv("KEY_ALIAS")
    val keyPasswordValue = (findProperty("key.password") as String?)
        ?: System.getenv("KEY_PASSWORD")
    val keystoreFile = keystorePath?.let { file(it) }
    val hasSigning = keystoreFile != null && keystoreFile.exists()
        && !keystorePassword.isNullOrBlank()
        && !keyAliasValue.isNullOrBlank()
        && !keyPasswordValue.isNullOrBlank()
    if (!hasSigning) {
        logger.warn(
            "Assinatura do release ausente: o APK vai sair NÃO ASSINADO. " +
                "Para assinar, defina keystore.path/password, key.alias e " +
                "key.password (ou as variáveis KEYSTORE_*) — ver GITHUB.md."
        )
    }

    signingConfigs {
        if (hasSigning) {
            create("release") {
                storeFile = keystoreFile
                storePassword = keystorePassword
                keyAlias = keyAliasValue
                keyPassword = keyPasswordValue
            }
        }
    }

    buildFeatures {
        aidl = true
        buildConfig = true
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            if (hasSigning) {
                signingConfig = signingConfigs.getByName("release")
            }
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
}

dependencies {
    // Shizuku 13.1.5 é o artefato mais recente no Maven Central
    // (o app Shizuku em si está na v13.6.0; a biblioteca cliente é 13.1.5).
    val shizuku = "13.1.5"
    implementation("dev.rikka.shizuku:api:$shizuku")
    implementation("dev.rikka.shizuku:provider:$shizuku")

    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.appcompat:appcompat:1.8.0")
    // RecyclerView 1.3.2 — lista do catálogo em "Escolher jogo"
    // (1.1.0): 800+ ports, com reciclagem de linhas e busca.
    implementation("androidx.recyclerview:recyclerview:1.3.2")
    // Coil 2.6.0 — capas dos jogos nos cartões da home (1.1.7):
    // carrega a `art.cover` do Recompa (SteamGridDB) com cache
    // em disco, sem código de rede próprio.
    implementation("io.coil-kt:coil:2.6.0")
    // WorkManager 2.9.0 — sync diário das 06:00 (1.0): trabalho
    // periódico persistente, com conhecimento do Doze; ver
    // sync/DailySyncWorker.kt para a escolha contra AlarmManager.
    implementation("androidx.work:work-runtime-ktx:2.9.0")
}
