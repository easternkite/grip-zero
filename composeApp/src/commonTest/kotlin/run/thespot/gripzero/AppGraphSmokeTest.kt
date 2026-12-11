package run.thespot.gripzero

import org.koin.core.context.startKoin
import org.koin.core.context.stopKoin
import run.thespot.gripzero.ui.DrivingStageRoute
import run.thespot.gripzero.ui.StageProgressStore
import run.thespot.gripzero.ui.StageSelectRoute
import run.thespot.weft.core.Weft
import run.thespot.weft.core.designsystem.WeftDesignSystem
import run.thespot.weft.core.game.WeftGameEngine
import run.thespot.weft.navigation.WeftNavEntry
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class AppGraphSmokeTest {
    @AfterTest
    fun tearDown() {
        stopKoin()
    }

    @Test
    fun koinGraphResolvesWeftPluginsAndAllFeatureNavEntries() {
        val koin = startKoin {
            modules(AppWeftModule().module())
        }.koin

        val weft = koin.get<Weft>()
        val designSystem = weft.get(WeftDesignSystem::class)
        assertNotNull(designSystem)
        assertEquals(true, designSystem.preferredDarkTheme)

        val gameEngine = weft.get(WeftGameEngine::class)
        assertNotNull(gameEngine)
        assertEquals("grip-zero-3d", gameEngine.id)

        val progressStore = koin.get<StageProgressStore>()
        assertNotNull(progressStore)

        val navEntries = koin.getAll<WeftNavEntry>()
        val registeredKeys = navEntries.flatMap { entry -> entry.routes.map { it.keyClass } }.toSet()
        assertTrue(StageSelectRoute::class in registeredKeys)
        assertTrue(DrivingStageRoute::class in registeredKeys)
        assertEquals(2, navEntries.size)
    }
}
