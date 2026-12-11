@file:OptIn(kotlin.js.ExperimentalWasmJsInterop::class)

package run.thespot.gripzero.ui

private const val WEB_PROGRESS_KEY = "grip_zero_progress_json"

actual fun readPersistedProgressJson(): String? = runCatching {
    jsLocalStorageGet(WEB_PROGRESS_KEY)
}.getOrNull()

actual fun writePersistedProgressJson(json: String) {
    runCatching {
        jsLocalStorageSet(WEB_PROGRESS_KEY, json)
    }
}

private fun jsLocalStorageGet(key: String): String? =
    js("window.localStorage.getItem(key)")

private fun jsLocalStorageSet(key: String, value: String): Unit =
    js("window.localStorage.setItem(key, value)")
