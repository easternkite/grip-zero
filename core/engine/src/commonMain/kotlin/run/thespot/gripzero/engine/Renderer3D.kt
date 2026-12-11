package run.thespot.gripzero.engine

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.VertexMode
import androidx.compose.ui.graphics.Vertices
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.tooling.preview.Preview
import run.thespot.gripzero.physics.StageCatalog
import run.thespot.gripzero.physics.StageOutcome
import run.thespot.gripzero.physics.VehiclePhysicsEngine
import run.thespot.gripzero.physics.VehicleSimulationState
import run.thespot.gripzero.physics.WeatherKind
import run.thespot.weft.core.game.WeftGameController
import run.thespot.weft.core.game.WeftGameState
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tan

data class Vec3(val x: Float, val y: Float, val z: Float) {
    operator fun plus(other: Vec3): Vec3 = Vec3(x + other.x, y + other.y, z + other.z)
    operator fun minus(other: Vec3): Vec3 = Vec3(x - other.x, y - other.y, z - other.z)
    operator fun times(s: Float): Vec3 = Vec3(x * s, y * s, z * s)
}

data class Camera3D(
    val position: Vec3,
    val yawRad: Float,
    val pitchRad: Float,
    val rollRad: Float = 0f,
    val fovDeg: Float = 58f,
) {
    private val cosY = cos(yawRad)
    private val sinY = sin(yawRad)
    private val cosP = cos(pitchRad)
    private val sinP = sin(pitchRad)
    private val cosR = cos(rollRad)
    private val sinR = sin(rollRad)

    fun toCameraSpace(p: Vec3): Vec3 = toCameraSpaceXYZ(p.x, p.y, p.z)

    fun toCameraSpaceXYZ(px: Float, py: Float, pz: Float): Vec3 {
        val dx = px - position.x
        val dy = py - position.y
        val dz = pz - position.z

        val xYaw = dx * cosY - dz * sinY
        val zYaw = dx * sinY + dz * cosY

        val yPitch = dy * cosP + zYaw * sinP
        val zPitch = -dy * sinP + zYaw * cosP

        return if (rollRad == 0f) {
            Vec3(xYaw, yPitch, zPitch)
        } else {
            Vec3(
                x = xYaw * cosR - yPitch * sinR,
                y = xYaw * sinR + yPitch * cosR,
                z = zPitch,
            )
        }
    }

    fun normalToCameraSpace(nx: Float, ny: Float, nz: Float): Vec3 {
        val xYaw = nx * cosY - nz * sinY
        val zYaw = nx * sinY + nz * cosY
        val yPitch = ny * cosP + zYaw * sinP
        val zPitch = -ny * sinP + zYaw * cosP
        return if (rollRad == 0f) {
            Vec3(xYaw, yPitch, zPitch)
        } else {
            Vec3(xYaw * cosR - yPitch * sinR, xYaw * sinR + yPitch * cosR, zPitch)
        }
    }

    fun focalLength(height: Float): Float =
        (height * 0.5f) / tan((fovDeg * 0.5f * PI / 180.0).toFloat())

    fun projectWithFocal(camPt: Vec3, width: Float, height: Float, focal: Float): Offset {
        val invZ = 1f / camPt.z.coerceAtLeast(Z_NEAR)
        return Offset(
            x = width * 0.5f + camPt.x * invZ * focal,
            y = height * 0.5f - camPt.y * invZ * focal,
        )
    }

    fun projectWorld(worldPt: Vec3, width: Float, height: Float): Offset? {
        val cam = toCameraSpace(worldPt)
        if (cam.z < Z_NEAR) return null
        return projectWithFocal(cam, width, height, focalLength(height))
    }

    companion object {
        const val Z_NEAR = 0.55f
    }
}

data class FogProfile(
    val color: Color,
    val density: Float,
    val sunDirWorld: Vec3,
    val sunColor: Color,
) {
    companion object {
        fun forWeather(weather: WeatherKind): FogProfile = when (weather) {
            WeatherKind.CLEAR_FROST -> FogProfile(
                color = Color(0xFF1A3354),
                density = 0.0048f,
                sunDirWorld = normalizeVec(0.45f, 0.55f, 0.70f),
                sunColor = Color(0xFFFFE4B5),
            )
            WeatherKind.SNOWFALL -> FogProfile(
                color = Color(0xFF334964),
                density = 0.0068f,
                sunDirWorld = normalizeVec(0.35f, 0.70f, 0.62f),
                sunColor = Color(0xFFE0F2FE),
            )
            WeatherKind.HEAVY_RAIN -> FogProfile(
                color = Color(0xFF1A2638),
                density = 0.0080f,
                sunDirWorld = normalizeVec(-0.30f, 0.80f, 0.52f),
                sunColor = Color(0xFF93C5FD),
            )
            WeatherKind.BLIZZARD -> FogProfile(
                color = Color(0xFF475B75),
                density = 0.0105f,
                sunDirWorld = normalizeVec(0.25f, 0.75f, 0.61f),
                sunColor = Color(0xFFF1F5F9),
            )
        }
    }
}

private fun normalizeVec(x: Float, y: Float, z: Float): Vec3 {
    val len = sqrt(x * x + y * y + z * z).coerceAtLeast(1e-5f)
    return Vec3(x / len, y / len, z / len)
}

private class Tri3D(
    val x0: Float, val y0: Float, val z0: Float,
    val x1: Float, val y1: Float, val z1: Float,
    val x2: Float, val y2: Float, val z2: Float,
    val color: Color,
    val avgDepth: Float,
)

/**
 * High-speed GPU-batched triangle scene builder with directional + hemisphere + specular
 * lighting, exponential atmospheric distance fog, near-plane clipping, and painter depth sorting.
 */
class RenderSceneBuilder(
    private val camera: Camera3D,
    private val width: Float,
    private val height: Float,
    private val fog: FogProfile,
) {
    private val tris = ArrayList<Tri3D>(4096)
    private val focal = camera.focalLength(height)
    private val sunDirCam = camera.normalToCameraSpace(
        fog.sunDirWorld.x,
        fog.sunDirWorld.y,
        fog.sunDirWorld.z,
    )

    fun shadeColor(
        base: Color,
        worldNormal: Vec3,
        camPos: Vec3,
        depth: Float,
        shininess: Float = 24f,
        specStrength: Float = 0.16f,
        unlit: Boolean = false,
    ): Color {
        val fogFactor = (1f - exp(-depth * fog.density)).coerceIn(0f, 0.94f)
        if (unlit) {
            return lerpColor(base, fog.color, fogFactor * 0.6f)
        }
        val sun = fog.sunDirWorld
        val ndotl = (worldNormal.x * sun.x + worldNormal.y * sun.y + worldNormal.z * sun.z).coerceIn(0f, 1f)

        // Hemisphere ambient: cool sky above, icy snow bounce below.
        val hemi = 0.5f + 0.5f * worldNormal.y
        val ambR = 0.24f + 0.22f * hemi
        val ambG = 0.29f + 0.26f * hemi
        val ambB = 0.38f + 0.32f * hemi

        val diff = 0.85f * ndotl
        var spec = 0f
        if (ndotl > 0.01f && specStrength > 0f && depth < 90f) {
            val vLen = sqrt(camPos.x * camPos.x + camPos.y * camPos.y + camPos.z * camPos.z).coerceAtLeast(1e-4f)
            val vx = -camPos.x / vLen
            val vy = -camPos.y / vLen
            val vz = -camPos.z / vLen
            val hx = sunDirCam.x + vx
            val hy = sunDirCam.y + vy
            val hz = sunDirCam.z + vz
            val hLen = sqrt(hx * hx + hy * hy + hz * hz).coerceAtLeast(1e-4f)
            val camN = camera.normalToCameraSpace(worldNormal.x, worldNormal.y, worldNormal.z)
            val ndoth = ((camN.x * hx + camN.y * hy + camN.z * hz) / hLen).coerceIn(0f, 1f)
            if (ndoth > 0f) {
                spec = ndoth.pow(shininess) * specStrength
            }
        }

        val litR = (base.red * (ambR + diff) + fog.sunColor.red * spec).coerceIn(0f, 1f)
        val litG = (base.green * (ambG + diff) + fog.sunColor.green * spec).coerceIn(0f, 1f)
        val litB = (base.blue * (ambB + diff) + fog.sunColor.blue * spec).coerceIn(0f, 1f)

        val invFog = 1f - fogFactor
        return Color(
            red = litR * invFog + fog.color.red * fogFactor,
            green = litG * invFog + fog.color.green * fogFactor,
            blue = litB * invFog + fog.color.blue * fogFactor,
            alpha = base.alpha,
        )
    }

    fun addQuadWorld(
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        p3: Vec3,
        baseColor: Color,
        unlit: Boolean = false,
        shininess: Float = 18f,
        specStrength: Float = 0.12f,
        cullBackfaces: Boolean = false,
        depthBias: Float = 0f,
    ) {
        val e1 = p1 - p0
        val e2 = p2 - p0
        val nx = e1.y * e2.z - e1.z * e2.y
        val ny = e1.z * e2.x - e1.x * e2.z
        val nz = e1.x * e2.y - e1.y * e2.x
        val len = sqrt(nx * nx + ny * ny + nz * nz).coerceAtLeast(1e-5f)
        val worldN = Vec3(nx / len, ny / len, nz / len)

        val c0 = camera.toCameraSpace(p0)
        val c1 = camera.toCameraSpace(p1)
        val c2 = camera.toCameraSpace(p2)
        val c3 = camera.toCameraSpace(p3)

        addCamTriangle(c0, c1, c2, worldN, baseColor, unlit, shininess, specStrength, cullBackfaces, depthBias)
        addCamTriangle(c0, c2, c3, worldN, baseColor, unlit, shininess, specStrength, cullBackfaces, depthBias)
    }

    fun addWorldTriangle(
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        worldNormal: Vec3,
        baseColor: Color,
        unlit: Boolean = false,
        shininess: Float = 24f,
        specStrength: Float = 0.16f,
        cullBackfaces: Boolean = true,
        depthBias: Float = 0f,
    ) {
        val c0 = camera.toCameraSpace(p0)
        val c1 = camera.toCameraSpace(p1)
        val c2 = camera.toCameraSpace(p2)
        addCamTriangle(c0, c1, c2, worldNormal, baseColor, unlit, shininess, specStrength, cullBackfaces, depthBias)
    }

    fun addCamTriangle(
        c0: Vec3,
        c1: Vec3,
        c2: Vec3,
        worldNormal: Vec3,
        baseColor: Color,
        unlit: Boolean = false,
        shininess: Float = 24f,
        specStrength: Float = 0.16f,
        cullBackfaces: Boolean = true,
        depthBias: Float = 0f,
    ) {
        val zNear = Camera3D.Z_NEAR
        val in0 = c0.z >= zNear
        val in1 = c1.z >= zNear
        val in2 = c2.z >= zNear
        if (!in0 && !in1 && !in2) return

        // Quick frustum bounds reject when all in front of near plane.
        if (in0 && in1 && in2) {
            emitClippedCamTri(c0, c1, c2, worldNormal, baseColor, unlit, shininess, specStrength, cullBackfaces, depthBias)
            return
        }

        // Clip triangle against z >= zNear (produces 1 or 2 triangles).
        val clipped = ArrayList<Vec3>(4)
        clipTriEdge(c0, in0, c1, in1, zNear, clipped)
        clipTriEdge(c1, in1, c2, in2, zNear, clipped)
        clipTriEdge(c2, in2, c0, in0, zNear, clipped)
        if (clipped.size < 3) return
        emitClippedCamTri(clipped[0], clipped[1], clipped[2], worldNormal, baseColor, unlit, shininess, specStrength, cullBackfaces, depthBias)
        if (clipped.size == 4) {
            emitClippedCamTri(clipped[0], clipped[2], clipped[3], worldNormal, baseColor, unlit, shininess, specStrength, cullBackfaces, depthBias)
        }
    }

    private fun clipTriEdge(
        a: Vec3,
        aIn: Boolean,
        b: Vec3,
        bIn: Boolean,
        zNear: Float,
        out: MutableList<Vec3>,
    ) {
        if (aIn) out.add(a)
        if (aIn != bIn) {
            val t = (zNear - a.z) / (b.z - a.z)
            out.add(Vec3(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, zNear))
        }
    }

    private fun emitClippedCamTri(
        v0: Vec3,
        v1: Vec3,
        v2: Vec3,
        worldNormal: Vec3,
        baseColor: Color,
        unlit: Boolean,
        shininess: Float,
        specStrength: Float,
        cullBackfaces: Boolean,
        depthBias: Float,
    ) {
        if (cullBackfaces) {
            val camN = camera.normalToCameraSpace(worldNormal.x, worldNormal.y, worldNormal.z)
            val cx = (v0.x + v1.x + v2.x) * (1f / 3f)
            val cy = (v0.y + v1.y + v2.y) * (1f / 3f)
            val cz = (v0.z + v1.z + v2.z) * (1f / 3f)
            // Face is visible if outward normal points toward camera at origin (dot(camN, -center) > 0).
            if (camN.x * cx + camN.y * cy + camN.z * cz > 0.02f) return
        }

        val inv0 = 1f / v0.z
        val inv1 = 1f / v1.z
        val inv2 = 1f / v2.z
        val hw = width * 0.5f
        val hh = height * 0.5f
        val sx0 = hw + v0.x * inv0 * focal
        val sy0 = hh - v0.y * inv0 * focal
        val sx1 = hw + v1.x * inv1 * focal
        val sy1 = hh - v1.y * inv1 * focal
        val sx2 = hw + v2.x * inv2 * focal
        val sy2 = hh - v2.y * inv2 * focal

        // Offscreen viewport cull.
        val minX = minOf(sx0, minOf(sx1, sx2))
        val maxX = maxOf(sx0, maxOf(sx1, sx2))
        if (maxX < -40f || minX > width + 40f) return
        val minY = minOf(sy0, minOf(sy1, sy2))
        val maxY = maxOf(sy0, maxOf(sy1, sy2))
        if (maxY < -40f || minY > height + 40f) return

        val avgZ = (v0.z + v1.z + v2.z) * (1f / 3f)
        val center = Vec3((v0.x + v1.x + v2.x) * (1f / 3f), (v0.y + v1.y + v2.y) * (1f / 3f), avgZ)
        val shaded = shadeColor(baseColor, worldNormal, center, avgZ, shininess, specStrength, unlit)

        tris.add(
            Tri3D(
                sx0, sy0, v0.z,
                sx1, sy1, v1.z,
                sx2, sy2, v2.z,
                shaded,
                avgZ + depthBias,
            ),
        )
    }

    fun renderVertices(scope: DrawScope) {
        if (tris.isEmpty()) return
        tris.sortByDescending { it.avgDepth }

        val n = tris.size
        val positions = ArrayList<Offset>(n * 3)
        val colors = ArrayList<Color>(n * 3)
        for (i in 0 until n) {
            val t = tris[i]
            positions.add(Offset(t.x0, t.y0))
            positions.add(Offset(t.x1, t.y1))
            positions.add(Offset(t.x2, t.y2))
            colors.add(t.color)
            colors.add(t.color)
            colors.add(t.color)
        }
        val vertices = Vertices(
            vertexMode = VertexMode.Triangles,
            positions = positions,
            textureCoordinates = positions,
            colors = colors,
            indices = emptyList(),
        )
        val paint = Paint().apply {
            color = Color.White
            isAntiAlias = false
        }
        scope.drawIntoCanvas { canvas ->
            canvas.drawVertices(vertices, BlendMode.Modulate, paint)
        }
    }
}

internal fun lerpColor(a: Color, b: Color, t: Float): Color {
    val k = t.coerceIn(0f, 1f)
    val inv = 1f - k
    return Color(
        red = a.red * inv + b.red * k,
        green = a.green * inv + b.green * k,
        blue = a.blue * inv + b.blue * k,
        alpha = a.alpha * inv + b.alpha * k,
    )
}

@Composable
fun GripZero3DViewport(
    controller: WeftGameController,
    modifier: Modifier = Modifier,
) {
    var paused by remember(controller) { mutableStateOf(false) }
    var weatherPhase by remember { mutableFloatStateOf(0f) }
    var wheelSpinRad by remember { mutableFloatStateOf(0f) }
    var lastResultNotified by remember { mutableStateOf<StageOutcome>(StageOutcome.Running) }
    val simState by GripZeroRuntime.simulationState.collectAsState()

    DisposableEffect(controller) {
        val bridge = GripZeroBridge(
            controller = controller,
            onPauseChanged = { paused = it },
        )
        controller.attachBridge(bridge)
        controller.transitionTo(WeftGameState.Running)
        onDispose { }
    }

    LaunchedEffect(controller, paused) {
        var prevNanos = 0L
        var accumulator = 0f
        while (true) {
            withFrameNanos { frameNanos ->
                if (prevNanos == 0L) {
                    prevNanos = frameNanos
                } else {
                    val rawDt = ((frameNanos - prevNanos) / 1_000_000_000.0).toFloat()
                    prevNanos = frameNanos
                    val clampedDt = rawDt.coerceIn(0f, 0.05f)
                    if (!paused) {
                        weatherPhase = (weatherPhase + clampedDt) % 100f
                        accumulator += clampedDt
                        var steps = 0
                        while (accumulator >= VehiclePhysicsEngine.FIXED_DT && steps < 3) {
                            val next = GripZeroRuntime.stepSimulation(VehiclePhysicsEngine.FIXED_DT)
                            val spinDelta = (next.vxMs * VehiclePhysicsEngine.FIXED_DT) / 0.34f
                            wheelSpinRad = (wheelSpinRad + spinDelta) % (2f * PI.toFloat())
                            if (next.outcome != StageOutcome.Running && next.outcome != lastResultNotified) {
                                lastResultNotified = next.outcome
                                val resultCode = when (val outcome = next.outcome) {
                                    is StageOutcome.Cleared -> "cleared:${outcome.stars}"
                                    is StageOutcome.Failed -> "failed:${outcome.reason.name}"
                                    StageOutcome.Running -> ""
                                }
                                if (resultCode.isNotEmpty()) {
                                    controller.receiveMessage("stage", "result", resultCode)
                                }
                            } else if (next.outcome == StageOutcome.Running) {
                                lastResultNotified = StageOutcome.Running
                            }
                            accumulator -= VehiclePhysicsEngine.FIXED_DT
                            steps += 1
                        }
                    }
                }
            }
        }
    }

    Canvas(modifier = modifier) {
        draw3DDrivingFrame(
            sim = simState,
            cameraMode = GripZeroRuntime.currentCameraMode(),
            showVectors = GripZeroRuntime.shouldShowVectors(),
            weatherPhase = weatherPhase,
            wheelSpinRad = wheelSpinRad,
        )
    }
}

fun DrawScope.draw3DDrivingFrame(
    sim: VehicleSimulationState,
    cameraMode: CameraMode,
    showVectors: Boolean,
    weatherPhase: Float,
    wheelSpinRad: Float = 0f,
) {
    val camera = buildCamera(sim, cameraMode, weatherPhase)
    val fog = FogProfile.forWeather(sim.stage.weather)

    drawSkyAndMountains(sim, camera, fog)

    // Pass 1: Road surface, snowbanks, black-ice specular glare, markings, skidmarks.
    val roadScene = RenderSceneBuilder(camera, size.width, size.height, fog)
    addRoadEnvironmentToScene(roadScene, sim, weatherPhase)
    roadScene.renderVertices(this)

    // Pass 2: Streetlamp light pools & vehicle headlight road glow (soft additive overlay).
    drawRoadGlows(camera, sim, weatherPhase)

    // Pass 3: Guardrails, bridge pylons, pine trees, chevrons, obstacles, finish gantry, player 3D vehicle.
    val worldScene = RenderSceneBuilder(camera, size.width, size.height, fog)
    addSceneryAndObstaclesToScene(worldScene, sim, weatherPhase)
    if (cameraMode == CameraMode.CHASE) {
        addVehicleMesh3D(worldScene, sim, showVectors, wheelSpinRad)
    }
    worldScene.renderVertices(this)

    // Pass 4: Crisp light blooms (taillights, hazard blinkers, streetlamp bulbs, spray, rain/snow).
    drawPostEffectsAndWeather(camera, sim, cameraMode, weatherPhase)
}

private fun buildCamera(
    sim: VehicleSimulationState,
    cameraMode: CameraMode,
    weatherPhase: Float,
): Camera3D {
    val roadHeading = sim.worldHeadingRad - sim.relHeadingRad
    val camHeading = if (cameraMode == CameraMode.CHASE) {
        roadHeading + sim.relHeadingRad * 0.45f
    } else {
        sim.worldHeadingRad
    }
    val shakeAmp = sim.impactShake * 0.14f
    val shakeX = sin(weatherPhase * 47f) * shakeAmp
    val shakeY = cos(weatherPhase * 61f) * shakeAmp * 0.6f
    val speedFovBoost = (sim.speedKmh / 24f).coerceIn(0f, 6.5f)

    return if (cameraMode == CameraMode.CHASE) {
        val isBus = sim.stage.vehicle.lengthM > 6f
        val backDist = if (isBus) 11.2f else 6.3f
        val camHeight = if (isBus) 3.9f else 2.38f
        Camera3D(
            position = Vec3(
                x = sim.worldX - sin(camHeading) * backDist + shakeX,
                y = sim.worldY + camHeight + shakeY,
                z = sim.worldZ - cos(camHeading) * backDist,
            ),
            yawRad = camHeading,
            pitchRad = 0.18f - sim.pitchRad * 0.35f,
            rollRad = sim.rollRad * 0.20f,
            fovDeg = 57f + speedFovBoost,
        )
    } else {
        val hoodForward = sim.stage.vehicle.lengthM * 0.16f
        val hoodHeight = sim.stage.vehicle.heightM * 0.88f
        Camera3D(
            position = Vec3(
                x = sim.worldX + sin(camHeading) * hoodForward + shakeX,
                y = sim.worldY + hoodHeight + shakeY,
                z = sim.worldZ + cos(camHeading) * hoodForward,
            ),
            yawRad = camHeading,
            pitchRad = 0.08f - sim.pitchRad * 0.7f,
            rollRad = sim.rollRad * 0.65f,
            fovDeg = 68f + speedFovBoost,
        )
    }
}

@Preview
@Composable
private fun GripZero3DViewportPreview() {
    val controller = remember { WeftGameController(WeftGameState.Running) }
    GripZero3DViewport(controller = controller)
}
