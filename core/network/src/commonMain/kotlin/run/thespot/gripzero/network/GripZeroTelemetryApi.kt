package run.thespot.gripzero.network

import de.jensklingenberg.ktorfit.http.GET
import io.ktor.client.HttpClient
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.serialization.kotlinx.json.json
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import org.koin.core.annotation.ComponentScan
import org.koin.core.annotation.Module
import org.koin.core.annotation.Single

@Serializable
data class RemoteStageChallengeDto(
    val id: String,
    val titleKo: String,
    val targetTime3StarSec: Float,
)

/**
 * Ktorfit network contract for optional remote challenge synchronization.
 * GRIP ZERO runs fully offline using its embedded 6-stage catalog when no remote host is set.
 */
interface GripZeroTelemetryApi {
    @GET("stages.json")
    suspend fun fetchStageChallenges(): List<RemoteStageChallengeDto>
}

expect fun createPlatformHttpClient(json: Json): HttpClient

fun buildDefaultGripZeroJson(): Json = Json {
    ignoreUnknownKeys = true
    isLenient = true
}

@Module
@ComponentScan
class NetworkKoinModule {
    @Single
    fun gripZeroJson(): Json = buildDefaultGripZeroJson()

    @Single
    fun httpClient(json: Json): HttpClient = createPlatformHttpClient(json)

    @Single
    fun provideTelemetryConfig(): TelemetryClientConfig = TelemetryClientConfig()
}

data class TelemetryClientConfig(
    val offlineFirst: Boolean = true,
)

internal fun HttpClient.installJsonContentNegotiation(json: Json): HttpClient = config {
    install(ContentNegotiation) {
        json(json)
    }
}
