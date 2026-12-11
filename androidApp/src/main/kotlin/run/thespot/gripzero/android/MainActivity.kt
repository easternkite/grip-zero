package run.thespot.gripzero.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import run.thespot.gripzero.App
import run.thespot.gripzero.initGripZeroAndroid
import run.thespot.gripzero.startGripZeroApp

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        initGripZeroAndroid(applicationContext)
        val weft = startGripZeroApp()
        setContent {
            App(weft)
        }
    }
}
