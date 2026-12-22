plugins {
    id("com.android.library")
}

android {
    namespace = "com.goreecloud.interactiveui"
    compileSdk {
        version = release(37) { minorApiLevel = 1 }
    }
    defaultConfig {
        minSdk = 26
        consumerProguardFiles("consumer-rules.pro")
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    // The shared fixtures, so that a device runs the same tests.
    sourceSets {
        named("androidTest") { assets.directories.add("../../../conformance") }
    }
    testOptions.unitTests.all {
        // Built by scripts/build-android.mjs for this computer.
        it.systemProperty("java.library.path", file("build/host").path)
        it.systemProperty("conformance", file("../../../conformance").path)
        it.inputs.dir("../../../conformance")
        it.inputs.files(fileTree("build/host"))
    }
    lint { abortOnError = true }
}

kotlin {
    explicitApi()
}

dependencies {
    testImplementation("junit:junit:4.13.2")
    // Android provides these classes on devices, but only stubs for tests here.
    testImplementation("org.json:json:20251224")
    androidTestImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test:runner:1.7.0")
}
