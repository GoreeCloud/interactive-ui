pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "InteractiveUIAndroid"
include(":interactive-ui", ":interactive-ui-compose")

// The example uses GoreeCloud UI, which is shared as source and not published.
// The libraries do not need it. Give an exact, unchanged checkout.
providers.environmentVariable("GC_UI_SOURCE").orNull?.let { path ->
    val expected = "2733f0eaa16f0c43b745a9042550d68c1ab07ef6"
    fun git(vararg arguments: String): String = providers.exec {
        workingDir = File(path)
        commandLine(listOf("git") + arguments)
    }.standardOutput.asText.get().trim()
    // Building leaves output there, which is fine. New or changed source is not.
    val output = Regex("""\?\? "?(.*/)?(\.gradle|\.kotlin|build)/"?""")
    val changes = git("status", "--porcelain").lines().filter { it.isNotEmpty() && !it.matches(output) }
    check(git("rev-parse", "HEAD") == expected && changes.isEmpty()) {
        "GC_UI_SOURCE must be an unchanged checkout of GoreeCloud/gc-ui at $expected"
    }
    include(":example")
    includeBuild(File(path, "android/material3-expressive")) {
        dependencySubstitution {
            substitute(module("com.goreecloud.ui:android-expressive")).using(project(":gc-ui-compose"))
        }
    }
}
