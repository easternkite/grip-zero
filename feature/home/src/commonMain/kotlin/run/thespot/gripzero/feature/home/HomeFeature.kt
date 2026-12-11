package run.thespot.gripzero.feature.home

import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import org.koin.core.annotation.ComponentScan
import org.koin.core.annotation.Factory
import org.koin.core.annotation.Module
import run.thespot.gripzero.network.TelemetryClientConfig
import run.thespot.gripzero.ui.DrivingStageRoute
import run.thespot.gripzero.ui.StageProgressStore
import run.thespot.gripzero.ui.StageSelectRoute
import run.thespot.weft.navigation.WeftNavController
import run.thespot.weft.navigation.WeftNavEntry
import run.thespot.weft.navigation.WeftNavRoute
import run.thespot.weft.navigation.weftNavRoute

@Module
@ComponentScan
class HomeKoinModule

@Factory(binds = [WeftNavEntry::class])
class HomeNavEntry(
    private val navController: WeftNavController,
    private val progressStore: StageProgressStore,
    private val telemetryConfig: TelemetryClientConfig,
) : WeftNavEntry {
    override val routes: List<WeftNavRoute<out NavKey>> = listOf(
        weftNavRoute<StageSelectRoute>(),
    )

    override fun install(scope: EntryProviderScope<NavKey>) {
        scope.entry<StageSelectRoute> {
            val records by progressStore.records.collectAsState()
            StageSelectScreen(
                records = records,
                offlineMode = telemetryConfig.offlineFirst,
                onSelectStage = { stageId ->
                    navController.push(DrivingStageRoute(stageId))
                },
            )
        }
    }
}
