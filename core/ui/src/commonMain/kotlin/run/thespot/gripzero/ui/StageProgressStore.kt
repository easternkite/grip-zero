package run.thespot.gripzero.ui

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import org.koin.core.annotation.Single
import run.thespot.gripzero.physics.StageCatalog
import run.thespot.gripzero.physics.StageDefinition

@Serializable
data class StageRecord(
    val stageId: String,
    val bestStars: Int = 0,
    val bestTimeSec: Float? = null,
    val attempts: Int = 0,
)

@Serializable
private data class PersistedProgressPayload(
    val records: Map<String, StageRecord> = emptyMap(),
)

expect fun readPersistedProgressJson(): String?
expect fun writePersistedProgressJson(json: String)

@Single
class StageProgressStore {
    private val jsonCodec = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    private val _records = MutableStateFlow(loadInitial())
    val records: StateFlow<Map<String, StageRecord>> = _records.asStateFlow()

    fun recordAttemptFailure(stageId: String) {
        val current = _records.value.toMutableMap()
        val prev = current[stageId] ?: StageRecord(stageId)
        current[stageId] = prev.copy(attempts = prev.attempts + 1)
        updateAndPersist(current)
    }

    fun recordClear(stageId: String, stars: Int, timeSec: Float) {
        val clampedStars = stars.coerceIn(1, 3)
        val current = _records.value.toMutableMap()
        val prev = current[stageId] ?: StageRecord(stageId)
        val newBestTime = when (val prevBest = prev.bestTimeSec) {
            null -> timeSec
            else -> minOf(prevBest, timeSec)
        }
        current[stageId] = prev.copy(
            bestStars = maxOf(prev.bestStars, clampedStars),
            bestTimeSec = newBestTime,
            attempts = prev.attempts + 1,
        )
        updateAndPersist(current)
    }

    fun totalStars(): Int = _records.value.values.sumOf { it.bestStars }

    fun nextRecommendedStage(): StageDefinition {
        val recs = _records.value
        return StageCatalog.stages.firstOrNull { (recs[it.id]?.bestStars ?: 0) == 0 }
            ?: StageCatalog.stages.first()
    }

    private fun loadInitial(): Map<String, StageRecord> {
        val raw = runCatching { readPersistedProgressJson() }.getOrNull() ?: return emptyMap()
        if (raw.isBlank()) return emptyMap()
        return runCatching {
            jsonCodec.decodeFromString<PersistedProgressPayload>(raw).records
        }.getOrDefault(emptyMap())
    }

    private fun updateAndPersist(next: Map<String, StageRecord>) {
        _records.value = next
        runCatching {
            val serialized = jsonCodec.encodeToString(PersistedProgressPayload(next))
            writePersistedProgressJson(serialized)
        }.getOrNull()
    }
}
