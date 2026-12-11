package run.thespot.gripzero

import android.content.Context
import run.thespot.gripzero.ui.AndroidProgressStorage

fun initGripZeroAndroid(context: Context) {
    AndroidProgressStorage.appContext = context.applicationContext
}
