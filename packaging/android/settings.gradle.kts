pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "zap-glass"
include(":lumina-video-bridge")
project(":lumina-video-bridge").projectDir = file(providers.gradleProperty("luminaBridge").get())
