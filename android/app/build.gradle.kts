plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.wwhdsync"
    compileSdk = 34

    defaultConfig {
        applicationId = "com.wwhdsync"
        minSdk = 26
        targetSdk = 34
        versionCode = 8
        versionName = "1.0"
    }

    buildFeatures {
        aidl = true
        buildConfig = true
    }

    buildTypes {
        release {
            isMinifyEnabled = false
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
    // WorkManager 2.9.0 — sync diário das 06:00 (1.0): trabalho
    // periódico persistente, com conhecimento do Doze; ver
    // sync/DailySyncWorker.kt para a escolha contra AlarmManager.
    implementation("androidx.work:work-runtime-ktx:2.9.0")
}
