package run.thespot.gripzero.ui

import android.content.Context

object AndroidProgressStorage {
    private const val PREFS_NAME = "grip_zero_progress"
    private const val KEY_JSON = "progress_json"

    var appContext: Context? = null
    private var memoryFallback: String? = null

    fun read(): String? {
        val ctx = appContext ?: return memoryFallback
        return ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE).getString(KEY_JSON, null)
    }

    fun write(json: String) {
        memoryFallback = json
        val ctx = appContext ?: return
        ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_JSON, json)
            .apply()
    }
}

actual fun readPersistedProgressJson(): String? = AndroidProgressStorage.read()

actual fun writePersistedProgressJson(json: String) {
    AndroidProgressStorage.write(json)
}
