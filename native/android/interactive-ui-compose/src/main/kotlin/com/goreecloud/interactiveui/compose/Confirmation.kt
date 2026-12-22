package com.goreecloud.interactiveui.compose

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.goreecloud.interactiveui.Effect
import com.goreecloud.interactiveui.Preview
import java.text.NumberFormat
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * Asks the user about consequential actions, one at a time.
 *
 * Pass [confirm] to an `ActionHost`, and place a [ConfirmationDialog] at the
 * top of the host's screen, never inside an interface.
 */
@Stable
public class Confirmation {
    private val turn = Mutex()
    private var answer: CompletableDeferred<Boolean>? = null

    internal var preview: Preview? by mutableStateOf(null)
        private set

    /** Waits for the user. Cancelling the coroutine closes the dialog. */
    public suspend fun confirm(preview: Preview): Boolean = turn.withLock {
        val waiting = CompletableDeferred<Boolean>()
        answer = waiting
        this.preview = preview
        try {
            waiting.await()
        } finally {
            this.preview = null
            answer = null
        }
    }

    internal fun answer(approved: Boolean) {
        answer?.complete(approved)
    }
}

@Composable
public fun rememberConfirmation(): Confirmation {
    val confirmation = remember { Confirmation() }
    // Nobody can answer once the screen is gone, and silence is not approval.
    DisposableEffect(confirmation) { onDispose { confirmation.answer(false) } }
    return confirmation
}

/** Shows the question [confirmation] is waiting for, if any. */
@Composable
public fun ConfirmationDialog(
    confirmation: Confirmation,
    text: InterfaceText = remember { InterfaceText() },
) {
    val preview = confirmation.preview ?: return
    val destructive = preview.effect == Effect.Destructive
    AlertDialog(
        onDismissRequest = { confirmation.answer(false) },
        title = { Text(preview.description) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(if (destructive) text.confirmDestructive else text.confirmWrite)
                if (preview.params.isNotEmpty()) {
                    // Chosen by the interface, so set apart from the host's words.
                    Text(text.confirmDetails, style = MaterialTheme.typography.titleSmall)
                }
                for ((name, value) in preview.params) {
                    Column(Modifier.semantics(mergeDescendants = true) {}) {
                        Text(name, style = MaterialTheme.typography.bodySmall)
                        Text(display(value, text), style = MaterialTheme.typography.bodyLarge)
                    }
                }
            }
        },
        confirmButton = {
            Button(
                onClick = { confirmation.answer(true) },
                colors = if (destructive) {
                    ButtonDefaults.buttonColors(
                        containerColor = MaterialTheme.colorScheme.error,
                        contentColor = MaterialTheme.colorScheme.onError,
                    )
                } else {
                    ButtonDefaults.buttonColors()
                },
            ) { Text(text.confirm) }
        },
        dismissButton = { TextButton(onClick = { confirmation.answer(false) }) { Text(text.cancel) } },
    )
}

private fun display(value: Any?, text: InterfaceText): String = when (value) {
    is Boolean -> if (value) text.yes else text.no
    is Number -> NumberFormat.getInstance().apply { maximumFractionDigits = 12 }.format(value)
    is List<*> -> value.joinToString { display(it, text) }
    else -> value.toString()
}
