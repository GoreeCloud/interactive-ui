package com.goreecloud.interactiveui.example

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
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

/** Turning the phone or changing to dark mode makes Android build a new screen. */
@RunWith(AndroidJUnit4::class)
class NewScreenTest {
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    @Test
    fun inputSurvivesANewScreen() {
        compose.onNodeWithContentDescription("Services").performScrollTo()
            .performSemanticsAction(SemanticsActions.SetProgress) { it(80f) }
        compose.onNodeWithText("Required memory").assertTextContains("32")
        compose.activityRule.scenario.recreate()
        compose.onNodeWithText("Required memory").assertTextContains("32")
        // Choosing the open sample again changes nothing either.
        compose.onNode(hasText("Memory calculator") and hasClickAction()).performScrollTo().performClick()
        compose.onNodeWithText("Required memory").assertTextContains("32")
        // It is still the same working interface.
        compose.onNode(hasText("Reset") and hasClickAction()).performScrollTo().performClick()
        compose.onNodeWithText("Required memory").assertTextContains("6.5")
    }

    @Test
    fun theChosenSampleAndTextSurviveANewScreen() {
        compose.onNode(hasText("Service controls") and hasClickAction()).performClick()
        val reason = compose.onNode(hasText("Reason") and hasSetTextAction())
        reason.performScrollTo().performTextInput("Slow")
        compose.activityRule.scenario.recreate()
        reason.assertTextContains("Slow")
    }
}
