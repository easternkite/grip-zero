package run.thespot.gripzero.ui

import platform.Foundation.NSUserDefaults

private const val IOS_PROGRESS_KEY = "grip_zero_progress_json"

actual fun readPersistedProgressJson(): String? =
    NSUserDefaults.standardUserDefaults.stringForKey(IOS_PROGRESS_KEY)

actual fun writePersistedProgressJson(json: String) {
    NSUserDefaults.standardUserDefaults.setObject(json, forKey = IOS_PROGRESS_KEY)
}
