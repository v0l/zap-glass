plugins {
    id("com.android.application") version "8.7.0"
    id("com.android.library") version "8.7.0" apply false
    id("org.jetbrains.kotlin.android") version "1.9.22"
}

val out = providers.gradleProperty("out").get()

allprojects {
    layout.buildDirectory.set(file("$out/gradle/$name"))
}

android {
    namespace = "stream.zap.glass"
    compileSdk = 36

    defaultConfig {
        applicationId = "stream.zap.glass"
        minSdk = 26
        targetSdk = 34
        versionCode = providers.gradleProperty("versionCode").get().toInt()
        versionName = providers.gradleProperty("versionName").get()
    }

    sourceSets["main"].apply {
        manifest.srcFile("AndroidManifest.xml")
        res.srcDirs("res")
        java.srcDirs("kotlin", providers.gradleProperty("glassBenchAndroid").get())
        jniLibs.srcDirs(providers.gradleProperty("jniLibs").get())
    }

    packaging.jniLibs.useLegacyPackaging = false

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    lint {
        checkReleaseBuilds = false
    }
}

dependencies {
    implementation(project(":lumina-video-bridge"))
    implementation("androidx.media3:media3-exoplayer:1.9.0")
    implementation("androidx.media3:media3-exoplayer-hls:1.9.0")
    implementation("androidx.media3:media3-exoplayer-dash:1.9.0")
}
