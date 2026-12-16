plugins {
    id("com.android.application")
}

// Signing settings come from the environment so no secret lives in the repo; without them release builds are unsigned.
// release.sh sets them from the keystore kept outside the repo.
val keystorePath: String? = System.getenv("PIDASH_KEYSTORE")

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
}
