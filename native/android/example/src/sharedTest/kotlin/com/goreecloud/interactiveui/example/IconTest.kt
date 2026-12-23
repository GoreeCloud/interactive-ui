package com.goreecloud.interactiveui.example

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.drawable.AdaptiveIconDrawable
import android.os.Build
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** The installed app shows the approved InteractiveUI icon. */
@RunWith(AndroidJUnit4::class)
class IconTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    @Test
    fun theAppShowsItsOwnIcon() {
        // The icon that the manifest names.
        val icon = context.getDrawable(context.applicationInfo.icon)
        assertTrue("$icon", icon is AdaptiveIconDrawable)
        icon as AdaptiveIconDrawable
        if (Build.VERSION.SDK_INT >= 33) assertNotNull("themed icon", icon.monochrome)

        val picture = Bitmap.createBitmap(SIZE, SIZE, Bitmap.Config.ARGB_8888)
        for (layer in listOf(icon.background, icon.foreground)) {
            layer.setBounds(0, 0, SIZE, SIZE)
            layer.draw(Canvas(picture))
        }
        System.getProperty("shots")?.let { folder ->
            File(folder).mkdirs()
            File(folder, "icon.png").outputStream().use { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }
        }
        // One point in each part, in the 108-unit space of the layers.
        fun color(x: Double, y: Double) = picture.getPixel((x * SCALE).toInt(), (y * SCALE).toInt())
        assertEquals("tile", Color.parseColor("#4338B0"), color(10.0, 10.0))
        assertEquals("dial block", Color.parseColor("#F1F0FF"), color(31.5, 37.0))
        assertEquals("slider block", Color.parseColor("#F1F0FF"), color(50.0, 63.5))
        assertEquals("chart block", Color.parseColor("#FFC857"), color(59.5, 41.0))
    }

    private companion object {
        const val SCALE = 4
        const val SIZE = 108 * SCALE
    }
}
