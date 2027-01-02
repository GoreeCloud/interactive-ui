# InteractiveUI for Android

Internal document revision: rev.6. External document version: 0.6.0. Last edited: 2027-01-01T23:28:54+00:00.

Draws InteractiveUI interfaces with Jetpack Compose on Android 8.0 and later. Not published yet; build it from this repository.

| Module | Purpose |
| --- | --- |
| `interactive-ui` | Kotlin access to the shared Rust core. It has no dependencies of its own |
| `interactive-ui-compose` | Draws interfaces with Material 3, in your app's theme |
| `example` | An ordinary app with the GoreeCloud UI theme and the [official icon](https://github.com/GoreeCloud/brand-assets/tree/main/products/interactive-ui). It uses no AI, account, network or permission |

All rules stay in the Rust core, so an interface behaves the same on Android and on the web. Kotlin only passes text to it and draws the result.

```kotlin
@Composable
fun Reply(ui: Interface, broker: Broker, execute: suspend (Permit) -> Any?) {
    val confirmation = rememberConfirmation()
    val host = remember(broker) { ActionHost(broker, confirmation::confirm, execute) }
    val tasks = rememberCoroutineScope()
    InterfaceView(ui, onRequest = { request ->
        tasks.launch { host.handle(request) { ui.revision } }
    })
    ConfirmationDialog(confirmation)
}
```

Android builds a new screen when the phone is turned or changes to dark mode. Keep `InteractiveUi`, your interfaces and brokers in a `ViewModel`, as the example does, so that nobody loses their input.

Android also ends apps in the background. To keep input then, save it and put it back when the same interface is ready again:

```kotlin
class Screen(kept: SavedStateHandle) : ViewModel() {
    private val earlier = kept.get<Bundle>("ui")?.getString("input")
    val ui = iui.open().apply { push(source); end(); earlier?.let { restoreInput(it) } }
    init {
        kept.setSavedStateProvider("ui") { Bundle().apply { putString("input", ui.saveInput()) } }
    }
}
```

`saveInput` needs an interface that is `Ready`, and `restoreInput` throws if the text does not fit. Saved input can be as large as a source, 256 KiB, while Android allows about 1 MB for everything an app keeps this way. Store many or large interfaces in your own files, protected like the conversation they belong to. Permissions are not saved: grant again what the new instance may do, and keep a withdrawn permission withdrawn.

Create one `InteractiveUi` for the app and call `open()` for each interface. `push` text as it arrives, then call `end`. Every object can be used from any thread. `broker.grant` decides what an interface may ask for; without a grant, everything outside the interface is denied.

`InteractiveUi.guide()` gives instructions for an AI model's system prompt. `readReply()` separates its answer while it arrives:

```kotlin
val reply = iui.readReply()
tokens.collect(reply::push)
reply.end()
for (part in reply.parts) when (part) {
    is ReplyPart.Text -> Markdown(part.text)        // your own
    is ReplyPart.Interactive -> InterfaceView(part.ui)
}
```

| Parameter of `InterfaceView` | Purpose |
| --- | --- |
| `onRequest` | Receives actions outside the interface; pass them to an `ActionHost` |
| `colors` | Colors for the success, warning and danger marks, which always have a symbol too |
| `text` | Translate the text the renderer adds |
| `components` | Replace or add how a component is drawn |

The core is built for 64-bit phones, so set `ndk { abiFilters += listOf("arm64-v8a", "x86_64") }` in your app. Otherwise a 32-bit phone may install it and then crash.

An interface takes the height it needs. Put it in your own scrolling container, and keep `ConfirmationDialog` outside anything an interface can draw.

## Build

You need Rust, Node 22, JDK 21, Gradle 9.4.1, the Android SDK (platform 37.1) and its NDK.

```text
rustup target add aarch64-linux-android x86_64-linux-android
node scripts/build-android.mjs
cd native/android
gradle :interactive-ui:testDebugUnitTest :interactive-ui-compose:testDebugUnitTest
```

The example also needs an unchanged checkout of [GoreeCloud UI](https://github.com/GoreeCloud/gc-ui) at the revision named in `settings.gradle.kts`, because its Android library is shared as source:

```text
export GC_UI_SOURCE=/path/to/gc-ui
gradle :example:testDebugUnitTest :example:assembleDebug
```

The UI tests save screenshots in `example/build/shots`. The same tests run on a connected device with `gradle connectedDebugAndroidTest`. `scripts/android-ended-app.py APK` ends the example on a device and checks that input is still there.
