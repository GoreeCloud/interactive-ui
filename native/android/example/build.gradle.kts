plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "com.goreecloud.interactiveui.example"
    compileSdk {
        version = release(37) { minorApiLevel = 1 }
    }
    defaultConfig {
        applicationId = "com.goreecloud.interactiveui.example"
        minSdk = 26
        targetSdk = 36
        versionCode = 4
        versionName = "0.1.0-alpha.4"
        // The core is built for these. Other phones must refuse the app, not crash.
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    buildFeatures { compose = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    sourceSets {
        // The same interfaces as the web example.
        named("main") {
            assets.directories.addAll(listOf("../../../conformance/valid", "../../../conformance/replies", "../../../apps/example/samples"))
        }
        // UI tests that run on this computer and on a device.
        named("test") { kotlin.directories.add("src/sharedTest/kotlin") }
        named("androidTest") { kotlin.directories.add("src/sharedTest/kotlin") }
    }
    testOptions {
        unitTests.isIncludeAndroidResources = true
        unitTests.all {
            it.systemProperty("java.library.path", file("../interactive-ui/build/host").path)
            it.systemProperty("shots", layout.buildDirectory.dir("shots").get().asFile.path)
            it.systemProperty("robolectric.pixelCopyRenderMode", "hardware")
            it.maxHeapSize = "2g"
        }
    }
    lint { abortOnError = true }
}

dependencies {
    implementation(project(":interactive-ui-compose"))
    implementation("com.goreecloud.ui:android-expressive:0.0.0")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.compose.ui:ui:1.13.0")
    implementation("androidx.compose.foundation:foundation:1.13.0")
    implementation("androidx.compose.material3:material3:1.5.0")
    debugImplementation("androidx.compose.ui:ui-test-manifest:1.13.0")
    for (test in listOf("testImplementation", "androidTestImplementation")) {
        test("androidx.compose.ui:ui-test-junit4:1.13.0")
        test("androidx.compose.ui:ui-test-junit4-accessibility:1.13.0")
        test("androidx.test.ext:junit:1.3.0")
    }
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.18.1")
    androidTestImplementation("androidx.test:runner:1.7.0")
}
