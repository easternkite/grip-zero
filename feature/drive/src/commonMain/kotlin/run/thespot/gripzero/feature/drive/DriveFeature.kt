package run.thespot.gripzero.feature.drive

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import org.koin.core.annotation.ComponentScan
import org.koin.core.annotation.Factory
import org.koin.core.annotation.Module
import run.thespot.gripzero.physics.StageCatalog
import run.thespot.gripzero.ui.DrivingStageRoute
import run.thespot.gripzero.ui.StageProgressStore
import run.thespot.weft.navigation.WeftNavController
import run.thespot.weft.navigation.WeftNavEntry
import run.thespot.weft.navigation.WeftNavRoute
import run.thespot.weft.navigation.weftNavRoute

@Module
@ComponentScan
class DriveKoinModule

@Factory(binds = [WeftNavEntry::class])
class DriveNavEntry(
    private val navController: WeftNavController,
    private val progressStore: StageProgressStore,
) : WeftNavEntry {
    override val routes: List<WeftNavRoute<out NavKey>> = listOf(
        weftNavRoute<DrivingStageRoute>(),
    )

    override fun install(scope: EntryProviderScope<NavKey>) {
        scope.entry<DrivingStageRoute> { route ->
            DrivingStageScreen(
                stageId = route.stageId,
                onNavigateStage = { nextId ->
                    navController.replaceCurrent(DrivingStageRoute(nextId))
                },
                onRecordClear = { stageId, stars, timeSec ->
                    progressStore.recordClear(stageId, stars, timeSec)
                },
                onRecordFailure = { stageId ->
                    progressStore.recordAttemptFailure(stageId)
                },
                onExitToMenu = {
                    navController.pop()
                },
            )
        }
    }
}
