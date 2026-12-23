package com.goreecloud.interactiveui

import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The library built for Android must give the same results on a device. */
class DeviceConformanceTest {
    private val assets = InstrumentationRegistry.getInstrumentation().context.assets
    private val iui = InteractiveUi()

    private fun read(path: String) = assets.open(path).use { it.readBytes().decodeToString() }

    private fun sources(kind: String) =
        assets.list(kind)!!.filter { it.endsWith(".iui") }.also { assertTrue(it.size >= 5) }

    @Test
    fun validInterfacesMatch() {
        for (name in sources("valid")) {
            val ui = iui.open(OpenOptions(strict = true))
            ui.push(read("valid/$name"))
            assertEquals(name, Status.Ready, ui.end())
            assertEquals(read("valid/$name".replace(".iui", ".json")), ui.document())
            assertEquals(read("valid/$name".replace(".iui", ".txt")), ui.text())
            // Also exercises Android's own JSON classes.
            assertEquals(name, ui.snapshot().view, iui.restore(ui.document()).snapshot().view)
        }
    }

    @Test
    fun repliesGiveTheExpectedParts() {
        val names = assets.list("replies")!!.filter { it.endsWith(".md") }
        assertTrue(names.size >= 10)
        for (name in names) {
            val reply = iui.readReply()
            read("replies/$name").chunked(5).forEach(reply::push)
            reply.end()
            assertEquals(name, ordered(JSONArray(read("replies/$name".replace(".md", ".json")))), ordered(summary(reply)))
        }
    }

    /** The same summary that `iui reply --json` prints. */
    private fun summary(reply: Reply) = JSONArray(
        reply.parts.map { part ->
            when (part) {
                is ReplyPart.Text -> JSONObject().put("text", part.text)
                is ReplyPart.Interactive -> {
                    val shown = part.ui.snapshot()
                    fun Diagnostic.json() =
                        JSONObject().put("code", code).put("message", message).put("line", line).put("column", column)
                    JSONObject().put(
                        "interface",
                        JSONObject().put("name", shown.name).put("status", shown.status.name.lowercase())
                            .put("warnings", JSONArray(shown.warnings.map { it.json() }))
                            .put("error", shown.error?.json() ?: JSONObject.NULL).put("text", part.ui.text()),
                    )
                }
            }
        },
    )

    /** JSON in one fixed order, because Android keeps none. */
    private fun ordered(json: Any?): String = when (json) {
        is JSONObject -> json.keys().asSequence().sorted().joinToString { "$it: ${ordered(json.get(it))}" }
        is JSONArray -> List(json.length()) { ordered(json.get(it)) }.toString()
        else -> json.toString()
    }

    @Test
    fun invalidInterfacesReportTheExpectedProblem() {
        for (name in sources("invalid")) {
            val source = read("invalid/$name")
            val ui = iui.open(OpenOptions(strict = true))
            ui.push(source)
            assertEquals(name, Status.Failed, ui.end())
            val error = ui.snapshot().error!!
            assertEquals(source.lines().first(), "// expect: ${error.code} ${error.line}:${error.column}")
        }
    }

    @Test
    fun numbersKeepTheirTypeThroughAndroidJson() {
        val ui = iui.open()
        ui.push("""interface A version "1" { state { n: integer = 1; x: number = 2 }
            view { NumberInput("N", id: "n", bind: n) NumberInput("X", id: "x", bind: x) } }""")
        ui.end()
        ui.input("x", 3.0)
        ui.input("n", 4L)
        assertEquals(listOf(4L, 3.0), ui.snapshot().view.map { it.value })
    }
}
