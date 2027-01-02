import org.jetbrains.kotlin.gradle.dsl.JvmTarget

// Plays the other apps in scripts/test-android.sh. Nobody gets this one.
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    compileSdk = 37
    namespace = "io.github.vito_lin_dev.rclinc.tester"
    defaultConfig {
        applicationId = "io.github.vito_lin_dev.rclinc.tester"
        minSdk = 29
        targetSdk = 37
        versionCode = 1
        versionName = "1"
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_11
    }
}
