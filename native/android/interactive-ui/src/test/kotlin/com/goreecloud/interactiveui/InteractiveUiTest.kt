package com.goreecloud.interactiveui

import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.coroutines.Continuation
import kotlin.coroutines.EmptyCoroutineContext
import kotlin.coroutines.cancellation.CancellationException
import kotlin.coroutines.startCoroutine
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class InteractiveUiTest {
    private val iui = InteractiveUi()

    private val source = """
        interface A version "1" {
          state { n: integer = 1; x: number = 2 }
          view {
            Slider("N", id: "n", bind: n, min: 0, max: 9)
            NumberInput("X", id: "x", bind: x)
            Button("Go", id: "go", action: go)
          }
          action go { request("svc.run", count: n) }
        }
    """

    private fun ready(): Interface = iui.open().apply {
        push(source)
        end()
    }

    private fun broker(effect: Effect = Effect.Write) = iui.createBroker().apply {
        register(
            ActionDefinition(
                "svc.run",
                "Run the service",
                effect,
                mapOf("count" to ParamDefinition(ValueType.Integer)),
            ),
        )
    }

    private fun grant(ui: Interface, expiresAt: Long = Long.MAX_VALUE / 2048) =
        Grant(ui.id, "svc.run", expiresAt)

    private fun refused(code: String, action: () -> Unit) {
        assertEquals(code, assertThrows(InteractiveUiException::class.java) { action() }.code)
    }

    /** Runs a suspending block that never really suspends. */
    private fun <T> now(block: suspend () -> T): T {
        var result: Result<T>? = null
        block.startCoroutine(Continuation(EmptyCoroutineContext) { result = it })
        return result!!.getOrThrow()
    }

    @Test
    fun integersAndNumbersStayDifferent() {
        val view = ready().snapshot().view
        assertEquals(1L, view[0].value)
        assertEquals(ValueType.Integer, view[0].valueType)
        assertEquals(2.0, view[1].value)
        assertEquals(ValueType.Number, view[1].valueType)
    }

    @Test
    fun snapshotsChangeOnlyWhenTheInterfaceDoes() {
        val ui = ready()
        var changes = 0
        val subscription = ui.subscribe { changes++ }
        val first = ui.snapshot()
        assertSame(first, ui.snapshot())
        assertEquals(emptyList<String>(), ui.input("n", 1).changed)
        assertSame(first, ui.snapshot())
        ui.input("n", 5)
        assertNotSame(first, ui.snapshot())
        assertEquals(1L, first.view[0].value)
        assertEquals(5L, ui.snapshot().view[0].value)
        refused("invalid-value") { ui.input("n", 50) }
        refused("invalid-value") { ui.input("n", 1.5) }
        refused("invalid-command") { ui.input("x", Double.NaN) }
        refused("invalid-command") { ui.input("x", Any()) }
        assertEquals(1, changes)
        subscription.close()
        ui.input("n", 6)
        assertEquals(1, changes)
    }

    @Test
    fun savedInputMovesToANewInstanceWithoutItsPermissions() {
        val broker = broker()
        val ui = ready()
        broker.grant(grant(ui))
        ui.input("n", 7)
        ui.input("x", 0.5)
        val (document, saved) = ui.document() to ui.saveInput()
        ui.close()

        val again = iui.restore(document)
        var changes = 0
        again.subscribe { changes++ }
        assertEquals(listOf("n", "x"), again.restoreInput(saved))
        assertEquals(listOf(7L, 0.5), again.snapshot().view.take(2).map { it.value })
        assertEquals(emptyList<String>(), again.restoreInput(saved))
        assertEquals(1, changes)
        refused("not-granted") { broker.submit(again.press("go").requests.single(), 1) }
        refused("incomplete") { iui.open().saveInput() }
    }

    @Test
    fun aStreamShowsComponentsEarlyAndAcceptsInputOnlyAtTheEnd() {
        val ui = iui.open()
        val seen = mutableSetOf<Int>()
        source.chunked(7).forEach {
            ui.push(it)
            seen += ui.snapshot().view.size
            refused("incomplete") { ui.press("go") }
        }
        assertTrue(seen.containsAll(listOf(0, 1, 2, 3)))
        assertEquals(Status.Ready, ui.end())
        assertEquals(1, ui.press("go").requests.size)
    }

    @Test
    fun closingKeepsTheLastPicture() {
        val ui = ready()
        ui.close()
        ui.close()
        assertEquals(3, ui.snapshot().view.size)
        refused("invalid-command") { ui.press("go") }
    }

    @Test
    fun runtimesAreSeparateAndClosingOneStopsOnlyIt() {
        val other = InteractiveUi()
        val (a, b) = ready() to other.open()
        assertNotEquals(a.id, b.id)
        other.close()
        refused("stopped") { b.push("interface") }
        assertEquals(1, a.press("go").requests.size)
    }

    @Test
    fun threadsCanShareARuntime() {
        val pool = Executors.newFixedThreadPool(4)
        val results = (0 until 40).map { i ->
            pool.submit<Any?> {
                val ui = ready()
                ui.input("n", i % 10)
                ui.snapshot().view[0].value
            }
        }
        results.forEachIndexed { i, result -> assertEquals((i % 10).toLong(), result.get(20, TimeUnit.SECONDS)) }
        pool.shutdown()
    }

    @Test
    fun anApprovedRequestRunsOnceWithItsReceipt() {
        val ui = ready()
        val broker = broker()
        val runs = mutableListOf<String>()
        val host = ActionHost(
            broker,
            confirm = { preview ->
                assertEquals("Run the service", preview.description)
                assertEquals(mapOf("count" to 1L), preview.params)
                true
            },
            execute = { permit ->
                runs += permit.idempotencyKey
                "done"
            },
        )
        val request = ui.press("go").requests.single()
        val denied = now { host.handle(request) { 1 } }
        assertEquals("not-granted", (denied as ActionResult.Denied).code)

        broker.grant(grant(ui))
        val first = now { host.handle(request) { 1 } } as ActionResult.Finished
        assertEquals(Execution.Succeeded("done"), first.receipt.result)
        assertEquals(first, now { host.handle(request) { 1 } })
        assertEquals(listOf("${ui.id}:1"), runs)
    }

    @Test
    fun declinedRevokedReplacedAndExpiredRequestsNeverRun() {
        fun attempt(
            expiresAt: Long = Long.MAX_VALUE / 2048,
            revision: Long = 1,
            confirm: (Broker, Interface) -> Boolean = { _, _ -> true },
        ): ActionResult {
            val ui = ready()
            val broker = broker(Effect.Destructive)
            broker.grant(grant(ui, expiresAt))
            val host = ActionHost(broker, { confirm(broker, ui) }, { fail("it ran") })
            return now { host.handle(ui.press("go").requests.single()) { revision } }
        }
        assertEquals(ActionResult.Declined, attempt { _, _ -> false })
        assertEquals("expired", (attempt(expiresAt = 1) as ActionResult.Denied).code)
        assertEquals("stale-revision", (attempt(revision = 2) as ActionResult.Denied).code)
        val revoked = attempt { broker, ui ->
            broker.revoke(ui.id, "svc.run")
            true
        }
        assertEquals("not-granted", (revoked as ActionResult.Denied).code)
    }

    @Test
    fun failuresUnknownOutcomesAndCancellationAreToldApart() {
        val cases = listOf(
            IllegalStateException("refused") to Execution.Failed("refused"),
            UnknownOutcomeException("timed out") to Execution.Unknown("timed out"),
            CancellationException("left") to Execution.Unknown("stopped before it was known to finish"),
        )
        for ((thrown, expected) in cases) {
            val ui = ready()
            val broker = broker(Effect.Read).apply { grant(grant(ui)) }
            var runs = 0
            val host = ActionHost(broker, { error("reads are not confirmed") }, {
                runs++
                throw thrown
            })
            val request = ui.press("go").requests.single()
            if (thrown is CancellationException) {
                assertThrows(CancellationException::class.java) { now { host.handle(request) { 1 } } }
            } else {
                now { host.handle(request) { 1 } }
            }
            val again = now { host.handle(request) { 1 } } as ActionResult.Finished
            assertEquals(expected, again.receipt.result)
            assertEquals(1, runs)
        }
    }

    @Test
    fun cancellingWhileAskingDeclines() {
        val ui = ready()
        val broker = broker().apply { grant(grant(ui)) }
        val host = ActionHost(broker, { throw CancellationException("left") }, { fail("it ran") })
        val request = ui.press("go").requests.single()
        assertThrows(CancellationException::class.java) { now { host.handle(request) { 1 } } }
        assertEquals("declined", (now { host.handle(request) { 1 } } as ActionResult.Denied).code)
    }

    @Test
    fun anUnusableReturnValueDoesNotHideASuccess() {
        for (value in listOf(null, Unit, Double.NaN, Long.MAX_VALUE, listOf(null))) {
            val ui = ready()
            val broker = broker(Effect.Read).apply { grant(grant(ui)) }
            val host = ActionHost(broker, { false }, { value })
            val result = now { host.handle(ui.press("go").requests.single()) { 1 } } as ActionResult.Finished
            assertEquals(Execution.Succeeded(true), result.receipt.result)
        }
    }

    @Test
    fun aReplyShowsTextAtOnceAndKeepsItsInterfaces() {
        val reply = iui.readReply()
        var told = 0
        reply.subscribe { told++ }
        reply.push("Try 😀".dropLast(1))
        assertEquals(listOf(ReplyPart.Text("Try ")), reply.parts)
        reply.push("😀".takeLast(1) + "\n```iui\ninterface A version \"1\" { state { n: integer = 1 } view { ")
        assertEquals(ReplyPart.Text("Try 😀\n"), reply.parts[0])
        val ui = (reply.parts[1] as ReplyPart.Interactive).ui
        assertEquals(Status.Loading, ui.status)
        val before = told
        reply.push("Slider(\"N\", id: \"n\", bind: n, min: 0, max: 9) } }\n")
        assertEquals("the interface reports its own changes", before, told)
        reply.push("```\nDone")
        assertEquals(Status.Ready, ui.status)
        ui.input("n", 5L)
        assertEquals(5L, ui.snapshot().view.single().value)
        reply.end()
        assertEquals(ReplyPart.Text("Done"), reply.parts[2])
        reply.close()
        reply.push("ignored")
        assertEquals(3, reply.parts.size)
        assertEquals(5L, ui.snapshot().view.single().value)
    }

    @Test
    fun theGuideFollowsTheHost() {
        val action = ActionDefinition(
            "svc.run",
            "Run it",
            Effect.Write,
            mapOf("count" to ParamDefinition(ValueType.Integer)),
        )
        val guide = iui.guide(listOf("Text", "Button"), listOf(action))
        assertTrue("`request(\"svc.run\", count: integer)`: Run it" in guide)
        assertTrue("- `Text(text)`" in guide && "- `Slider(" !in guide)
        assertTrue("- `Slider(" in iui.guide() && "None are available" in iui.guide())
    }
}
