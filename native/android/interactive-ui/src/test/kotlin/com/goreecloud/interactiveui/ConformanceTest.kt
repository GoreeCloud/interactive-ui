package com.goreecloud.interactiveui

import java.io.File
import org.junit.Assert.assertEquals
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
