package com.goreecloud.interactiveui.example

import android.os.Bundle
import android.os.Parcel
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.android.controller.ActivityController

/**
 * Android ends apps in the background and keeps only a small copy of their
 * state. `scripts/android-ended-app.py` does the same on a real system.
 */
@RunWith(AndroidJUnit4::class)
class EndedAppTest {
    @get:Rule
    val compose = createEmptyComposeRule()

    private fun button(label: String) = compose.onNode(hasText(label) and hasClickAction())

    private fun field(label: String) = compose.onNode(hasText(label) and hasSetTextAction())

    private fun start(kept: Bundle? = null): ActivityController<MainActivity> =
        Robolectric.buildActivity(MainActivity::class.java).run { if (kept == null) setup() else setup(kept) }

    /** End the app as Android does and start it again from its copy. */
    private fun ActivityController<MainActivity>.endAndStart(): ActivityController<MainActivity> {
        compose.waitForIdle()
        val kept = Bundle()
        pause().stop().saveInstanceState(kept).destroy()
        // As bytes, so that no object of the old app can slip through.
        val bytes = Parcel.obtain().run { writeBundle(kept); marshall().also { recycle() } }
        val copy = Parcel.obtain().run {
            unmarshall(bytes, 0, bytes.size)
            setDataPosition(0)
            readBundle(MainActivity::class.java.classLoader).also { recycle() }
        }
        return start(copy)
    }

    @Test
    fun enteredValuesAreStillThere() {
        val app = start()
        compose.onNodeWithContentDescription("Services").performScrollTo()
            .performSemanticsAction(SemanticsActions.SetProgress) { it(80f) }
        compose.onNodeWithText("Required memory").assertTextContains("32")
        // Twice, because the copy must also be made from a restored app.
        val again = app.endAndStart().endAndStart()
        compose.onNodeWithText("Required memory").assertTextContains("32")
        button("Reset").performScrollTo().performClick()
        compose.onNodeWithText("Required memory").assertTextContains("6.5")
        again.pause().stop().destroy()
    }

    @Test
    fun aForbiddenActionStaysForbidden() {
        val app = start()
        button("Service controls").performClick()
        field("Reason").performScrollTo().performTextInput("Slow")
        button("Forbid restarts").performScrollTo().performClick()
        val again = app.endAndStart()
        field("Reason").assertTextContains("Slow")
        button("Allow restarts").assertExists()
        button("Restart").performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNode(hasText("service.restart: denied", substring = true)).assertExists()

        // The log is kept too. Without it, the screen would contradict itself.
        val last = again.endAndStart()
        compose.onNode(hasText("service.restart: denied", substring = true)).assertExists()
        compose.onNodeWithText("Requests made: 1").assertExists()
        last.pause().stop().destroy()
    }

    @Test
    fun anInterfaceInsideAnAnswerKeepsItsInput() {
        val app = start()
        button("Example answer").performClick()
        compose.onNodeWithContentDescription("Years").performScrollTo()
            .performSemanticsAction(SemanticsActions.SetProgress) { it(10f) }
        compose.onNodeWithText("Monthly payment").assertTextContains("170.32", substring = true)
        val again = app.endAndStart()
        compose.onNodeWithText("Monthly payment").assertTextContains("170.32", substring = true)
        again.pause().stop().destroy()
    }
}
