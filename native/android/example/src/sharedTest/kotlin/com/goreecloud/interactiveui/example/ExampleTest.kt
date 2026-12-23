package com.goreecloud.interactiveui.example

import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ComposeTimeoutException
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasStateDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.accessibility.enableAccessibilityChecks
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.printToString
import androidx.compose.ui.test.tryPerformAccessibilityChecks
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ExampleTest {
    @get:Rule
    val compose = createComposeRule()

    private fun show(sample: String, dark: Boolean = false) = compose.setContent { ExampleApp(remember { ExampleState(sample) }, dark) }

    private fun button(label: String): SemanticsNodeInteraction =
        compose.onNode(hasText(label) and hasClickAction())

    private fun field(label: String): SemanticsNodeInteraction =
        compose.onNode(hasText(label) and hasSetTextAction())

    private fun slide(label: String, position: Float) {
        compose.onNodeWithContentDescription(label).performScrollTo()
            .performSemanticsAction(SemanticsActions.SetProgress) { it(position) }
    }

    /** Scrolls the table sideways and then the page, as a person would. */
    private fun cell(text: String) {
        val cell = compose.onNodeWithText(text).performScrollTo()
        val page = compose.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.VerticalScrollAxisRange))
        val below = cell.fetchSemanticsNode().positionInRoot.y - page.fetchSemanticsNode().size.height / 2
        page.performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, below) }
        cell.assertIsDisplayed()
    }

    private fun appears(text: String) {
        try {
            compose.waitUntil(5_000) { compose.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
        } catch (e: ComposeTimeoutException) {
            throw AssertionError("\"$text\" did not appear in:\n${compose.onAllNodes(isRoot()).printToString()}", e)
        }
    }

    /** Gives a reason and presses Restart, which the interface counts. */
    private fun requestRestart() {
        field("Reason").performScrollTo().performTextInput("Slow")
        // The keyboard moves the page while it opens, so a tap could miss.
        var last: Rect? = null
        var still = 0
        while (still < 10) {
            val now = button("Restart").performScrollTo().fetchSemanticsNode().boundsInRoot
            still = if (now == last) still + 1 else 0
            last = now
            Thread.sleep(50)
        }
        button("Restart").performClick()
        appears("Requests made: 1")
        // The keyboard would cover the answer.
        field("Reason").assertIsNotFocused()
    }

    @Test
    fun aSliderRecalculatesOnTheDevice() {
        show("memory-calculator")
        compose.onNodeWithText("Required memory").assertTextContains("6.5")
        compose.onNodeWithText("Fits in memory").performScrollTo().assertIsDisplayed()
        slide("Services", 80f)
        compose.onNodeWithText("Required memory").assertTextContains("32")
        compose.onNodeWithText("Memory capacity exceeded").performScrollTo().assertIsDisplayed()
        compose.onAllNodesWithText("Fits in memory").assertCountEquals(0)
        button("Reset").performScrollTo().performClick()
        compose.onNodeWithText("Required memory").assertTextContains("6.5")
    }

    @Test
    fun aSliderKeepsToItsSteps() {
        show("memory-calculator")
        slide("Memory per service", 500f)
        // The nearest multiple of 64 above the minimum of 64.
        compose.onNodeWithText("Required memory").assertTextContains("8")
        compose.onNodeWithContentDescription("Memory per service")
            .assert(hasStateDescription("512 MiB"))
    }

    @Test
    fun typingPassesThroughIncompleteNumbers() {
        show("what-if")
        val amount = field("Monthly amount").performScrollTo()
        amount.performTextClearance()
        compose.onNodeWithText("Enter a number", substring = true, useUnmergedTree = true).assertExists()
        amount.performTextInput("200")
        amount.performTextInput(",5")
        amount.assertTextContains("200,5")
        compose.onNodeWithText("Balance").assertTextContains("7887.33")
        amount.performTextReplacement("100001")
        compose.onNodeWithText("Not accepted: out of range", useUnmergedTree = true).assertExists()
        compose.onNodeWithText("Balance").assertTextContains("7887.33")
    }

    @Test
    fun detailsFollowTheirSwitch() {
        show("what-if")
        compose.onAllNodesWithText("Paid in").assertCountEquals(0)
        button("Show details").performScrollTo().performClick()
        cell("Paid in")
        compose.onNodeWithText("5,400").assertExists()
        // A small table still fills its frame, like everything above it.
        val table = compose.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.CollectionInfo))
        val full = field("Monthly amount").fetchSemanticsNode().size.width
        val missing = full - table.fetchSemanticsNode().size.width
        assertTrue("$missing pixels are empty", missing <= 8)
    }

    @Test
    fun aMissingValueIsExplainedAndRecovers() {
        show("trend")
        compose.onNodeWithText("Average per day").assertTextContains("Not available: division by zero")
        slide("Days", 1f)
        compose.onNodeWithText("Average per day").assertTextContains("1,240")
        button("Show data").performScrollTo().performClick()
        cell("60.5")
    }

    @Test
    fun everyTableColumnCanBeReached() {
        show("trend")
        cell("Reference")
        cell("Amount")
        compose.onNodeWithText("Salary correction").assertExists()
    }

    @Test
    fun aChoiceIsMadeFromAList() {
        show("trend")
        compose.onNodeWithText("Currency").performScrollTo().performClick()
        compose.onNodeWithText("USD").performClick()
        compose.onNodeWithText("Currency").assertTextContains("USD")
    }

    @Test
    fun anActionRunsOnlyAfterConfirming() {
        show("external-action")
        button("Restart").performScrollTo().assertIsNotEnabled()
        requestRestart()
        compose.onNode(isDialog()).assertExists()
        compose.onNodeWithText("Restart a service").assertIsDisplayed()
        compose.onNodeWithText("reason").assertTextContains("Slow")
        button("Confirm").performClick()
        appears("service.restart: succeeded (simulated)")
        compose.onNode(isDialog()).assertDoesNotExist()
        // The action cleared the field, which must not keep the old text.
        compose.onAllNodesWithText("Slow").assertCountEquals(0)
    }

    @Test
    fun cancellingDeclines() {
        show("external-action")
        requestRestart()
        button("Cancel").performClick()
        appears("service.restart: you declined")
    }

    @Test
    fun aRevokedPermissionIsDeniedWithoutAsking() {
        show("external-action")
        button("Forbid restarts").performClick()
        requestRestart()
        appears("service.restart: denied, this interface may not use the action")
        compose.onNode(isDialog()).assertDoesNotExist()
    }

    @Test
    fun aStreamedInterfaceUnlocksWhenComplete() {
        show("memory-calculator")
        compose.mainClock.autoAdvance = false
        button("Stream it").performClick()
        // The complete interface leaves first. Then a new slider arrives.
        for (arrived in listOf(false, true)) {
            compose.mainClock.advanceTimeUntil(10_000) {
                compose.onAllNodesWithContentDescription("Services").fetchSemanticsNodes().isNotEmpty() == arrived
            }
        }
        compose.onNodeWithContentDescription("Services").assertIsNotEnabled()
        compose.mainClock.autoAdvance = true
        compose.mainClock.advanceTimeBy(5_000)
        compose.waitForIdle()
        compose.onNodeWithContentDescription("Services").assertIsEnabled()
    }

    @Test
    fun anAnswerHasTextAndAWorkingInterface() {
        show("loan")
        compose.onNodeWithText("Try your own numbers:", substring = true).assertExists()
        compose.onNodeWithText("Fees and insurance are not included.", substring = true).assertExists()
        compose.onAllNodesWithText("```", substring = true).assertCountEquals(0)
        compose.onNodeWithText("Monthly payment").assertTextContains("293.49")
        slide("Years", 10f)
        compose.onNodeWithText("Monthly payment").assertTextContains("170.32")
    }

    @Test
    fun flawedPartsAreReplacedAndTheRestWorks() {
        show("unsupported")
        compose.onNodeWithText("Hologram is not available here.").assertExists()
        compose.onNodeWithText("Button is not available here.").assertExists()
        compose.onNodeWithText("<img src=x onerror=alert(1)> is shown as text.").assertExists()
        button("One more").performScrollTo().performClick()
        field("Seats").assertTextContains("3")
    }

    @Test
    fun everySampleIsAccessible() {
        compose.enableAccessibilityChecks()
        val current = mutableStateOf("memory-calculator" to false)
        compose.setContent {
            val (sample, dark) = current.value
            key(sample, dark) { ExampleApp(remember { ExampleState(sample) }, dark) }
        }
        for (sample in listOf("memory-calculator", "what-if", "trend", "external-action", "unsupported", "loan")) {
            for (dark in listOf(false, true)) {
                current.value = sample to dark
                compose.waitForIdle()
                compose.onRoot().tryPerformAccessibilityChecks()
            }
        }
    }
}
