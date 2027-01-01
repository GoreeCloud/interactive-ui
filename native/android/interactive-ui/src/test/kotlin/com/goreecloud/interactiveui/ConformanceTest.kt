package com.goreecloud.interactiveui

import java.io.File
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** The native library must reproduce the shared fixtures exactly. */
class ConformanceTest {
    private val iui = InteractiveUi()
    private val root = File(System.getProperty("conformance")!!)

    private fun sources(kind: String): List<File> =
        root.resolve(kind).listFiles { file -> file.extension == "iui" }!!.sorted().also {
            assertTrue(it.size >= 5)
        }

    private fun open(source: String): Interface =
        iui.open(OpenOptions(strict = true)).apply {
            push(source)
            end()
        }

    @Test
    fun validInterfacesMatchTheirCanonicalFormAndText() {
        for (file in sources("valid")) {
            val source = file.readText()
            val whole = open(source)
            assertEquals(file.name, Status.Ready, whole.status)
            assertEquals(file.resolveSibling("${file.nameWithoutExtension}.json").readText(), whole.document())
            assertEquals(file.resolveSibling("${file.nameWithoutExtension}.txt").readText(), whole.text())

            val streamed = iui.open(OpenOptions(strict = true))
            // By code point, because half of a surrogate pair is not text.
            source.codePoints().forEach { streamed.push(String(Character.toChars(it))) }
            streamed.end()
            assertEquals(file.name, whole.snapshot(), streamed.snapshot())
            assertEquals(file.name, whole.snapshot().view, iui.restore(whole.document()).snapshot().view)
        }
    }

    @Test
    fun repliesGiveTheExpectedParts() {
        val files = root.resolve("replies").listFiles { file -> file.extension == "md" }!!
        assertTrue(files.size >= 10)
        for (file in files) {
            val expected = JSONArray(file.resolveSibling("${file.nameWithoutExtension}.json").readText())
            for (size in listOf(1, 7, Int.MAX_VALUE)) {
                val reply = iui.readReply()
                file.readText().chunked(size).forEach(reply::push)
                reply.end()
                assertEquals("${file.name} in pieces of $size", ordered(expected), ordered(summary(reply)))
            }
        }
    }

    @Test
    fun savedInputIsRestoredOrRefused() {
        val cases = JSONArray(root.resolve("saved-input.json").readText()).objects()
        assertTrue(cases.size > 20)
        for (case in cases) {
            val name = case.getString("name")
            val ui = open(root.resolve("valid/${case.getString("interface")}.iui").readText())
            val before = ui.snapshot()
            val saved = case.getString("saved")
            if (case.has("refused")) {
                val error = assertThrows(name, InteractiveUiException::class.java) { ui.restoreInput(saved) }
                assertEquals(name, case.getString("refused"), error.code)
                assertSame(name, before, ui.snapshot())
            } else {
                assertEquals(name, case.getJSONArray("restored").strings(), ui.restoreInput(saved))
                assertEquals(name, ordered(JSONObject(saved)), ordered(JSONObject(ui.saveInput())))
            }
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
        for (file in sources("invalid")) {
            val ui = open(file.readText())
            assertEquals(file.name, Status.Failed, ui.status)
            val error = ui.snapshot().error!!
            assertEquals(
                file.name,
                file.readLines().first(),
                "// expect: ${error.code} ${error.line}:${error.column}",
            )
        }
    }
}
