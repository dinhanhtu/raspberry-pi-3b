plugins {
    id("com.android.application")
}

android {
    namespace = "us.ninosh.pidash"
    compileSdk = 36
    // The build-tools of the Nix SDK: AGP cannot install its own into the read-only store.
    buildToolsVersion = "36.0.0"

    defaultConfig {
        applicationId = "us.ninosh.pidash"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1"
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    testImplementation("junit:junit:4.13.2")
}
