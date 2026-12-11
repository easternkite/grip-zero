package run.thespot.gripzero.core.network

import io.ktor.client.HttpClient
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.serialization.kotlinx.json.json
import kotlinx.serialization.json.Json

class WeftNetworkClient(
    private val json: Json = Json { ignoreUnknownKeys = true },
) {
    val httpClient: HttpClient = HttpClient {
        install(ContentNegotiation) {
            json(json)
        }
    }
}
