package run.thespot.gripzero

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import org.koin.mp.KoinPlatform
import run.thespot.gripzero.ui.StageSelectRoute
import run.thespot.weft.navigation.WeftNavController
import run.thespot.weft.navigation.WeftNavEntry
import run.thespot.weft.navigation.WeftNavHost

// WEFT_MISSING_COMPOSE_PREVIEW: AppNavigation requires the started Koin graph and WeftNavHost; AppPreview renders WeftScaffold directly.
@Suppress("WEFT_MISSING_COMPOSE_PREVIEW")
@Composable
fun AppNavigation() {
    val koin = remember { KoinPlatform.getKoin() }
    val navEntries = remember(koin) { koin.getAll<WeftNavEntry>() }
    val navController = remember(koin) { koin.get<WeftNavController>() }
    WeftNavHost(
        entries = navEntries,
        startRoute = StageSelectRoute,
        controller = navController,
    )
}
