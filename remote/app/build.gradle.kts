plugins {
    id("com.android.application")
}

// Signing settings come from the environment so no secret lives in the repo; without them release builds are
// unsigned. release.sh sets them from the keystore kept outside the repo (the one the WebView app is signed with).
val keystorePath: String? = System.getenv("PIDASH_KEYSTORE")

android {
    namespace = "us.ninosh.pidashremote"
    compileSdk = 36
    buildToolsVersion = "36.0.0"

    defaultConfig {
        applicationId = "us.ninosh.pidashremote"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1"
    }

    signingConfigs {
        if (keystorePath != null) {
            create("release") {
                storeFile = file(keystorePath)
                storePassword = System.getenv("PIDASH_STORE_PASS")
                keyAlias = System.getenv("PIDASH_KEY_ALIAS")
                keyPassword = System.getenv("PIDASH_STORE_PASS")
            }
        }
    }

    buildTypes {
        release {
            if (keystorePath != null) signingConfig = signingConfigs.getByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    testImplementation("junit:junit:4.13.2")
    // The android.jar org.json is a stub that throws in unit tests, so tests bring the real one.
    testImplementation("org.json:json:20240303")
}
