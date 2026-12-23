package com.goreecloud.interactiveui.example

import android.graphics.Bitmap
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import java.io.File
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.ParameterizedRobolectricTestRunner.Parameters
import org.robolectric.RuntimeEnvironment

/** Saves pictures for people to look at, in `build/shots`. */
@RunWith(ParameterizedRobolectricTestRunner::class)
class ScreenshotTest(private val sample: String, private val dark: Boolean, private val size: String) {
    @get:Rule
    val compose = createComposeRule()

    private fun save(name: String, bitmap: Bitmap) {
        val folder = File(System.getProperty("shots")!!).apply { mkdirs() }
        val file = folder.resolve("$name-$size-${if (dark) "dark" else "light"}.png")
        file.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test
    fun picture() {
        if (size == "tablet") RuntimeEnvironment.setQualifiers("w840dp-h1600dp-mdpi")
        if (size == "largetext") RuntimeEnvironment.setFontScale(2f)
        compose.setContent { ExampleApp(remember { ExampleState(sample) }, dark) }
        compose.waitForIdle()
        save(sample, compose.onRoot().captureToImage().asAndroidBitmap())
        if (sample == "what-if") {
            compose.onNode(hasText("Show details") and hasClickAction()).performClick()
            compose.waitForIdle()
            save("details", compose.onRoot().captureToImage().asAndroidBitmap())
        }
        if (sample == "external-action") {
            compose.onNode(hasText("Reason") and hasSetTextAction()).performTextInput("Uploads are stuck")
            compose.onNode(hasText("Restart") and hasClickAction()).performClick()
            compose.waitForIdle()
            save("dialog", compose.onNode(isDialog()).captureToImage().asAndroidBitmap())
        }
    }

    companion object {
        @JvmStatic
        @Parameters(name = "{0}, dark {1}, {2}")
        fun cases(): List<Array<Any>> =
            listOf("memory-calculator", "what-if", "trend", "external-action", "unsupported", "loan").flatMap { sample ->
                listOf(false, true).flatMap { dark -> listOf("phone", "tablet", "largetext").map { arrayOf(sample, dark, it) } }
            }
    }
}
