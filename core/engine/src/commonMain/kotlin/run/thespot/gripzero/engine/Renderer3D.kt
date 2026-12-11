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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.tooling.preview.Preview
import run.thespot.gripzero.physics.StageCatalog
import run.thespot.gripzero.physics.StageOutcome
import run.thespot.gripzero.physics.VehiclePhysicsEngine
import run.thespot.gripzero.physics.VehicleSimulationState
import run.thespot.weft.core.game.WeftGameController
import run.thespot.weft.core.game.WeftGameState
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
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
    val fovDeg: Float = 62f,
) {
    fun toCameraSpace(p: Vec3): Vec3 {
        val d = p - position
        val cosY = cos(yawRad)
        val sinY = sin(yawRad)
        val xYaw = d.x * cosY - d.z * sinY
        val zYaw = d.x * sinY + d.z * cosY

        val cosP = cos(pitchRad)
        val sinP = sin(pitchRad)
        val yPitch = d.y * cosP + zYaw * sinP
        val zPitch = -d.y * sinP + zYaw * cosP

        return if (rollRad == 0f) {
            Vec3(xYaw, yPitch, zPitch)
        } else {
            val cosR = cos(rollRad)
            val sinR = sin(rollRad)
            Vec3(
                x = xYaw * cosR - yPitch * sinR,
                y = xYaw * sinR + yPitch * cosR,
                z = zPitch,
            )
        }
    }

    fun project(camPt: Vec3, width: Float, height: Float): Offset {
        val focal = (height * 0.5f) / tan((fovDeg * 0.5f * PI / 180.0).toFloat())
        val invZ = 1f / camPt.z.coerceAtLeast(Z_NEAR)
        return Offset(
            x = width * 0.5f + camPt.x * invZ * focal,
            y = height * 0.5f - camPt.y * invZ * focal,
        )
    }

    companion object {
        const val Z_NEAR = 0.55f
    }
}

data class Poly3D(
    val camVertices: List<Vec3>,
    val fillColor: Color,
    val strokeColor: Color? = null,
    val strokeWidth: Float = 1.2f,
    val avgDepth: Float,
)

class RenderSceneBuilder(
    private val camera: Camera3D,
    private val width: Float,
    private val height: Float,
) {
    private val polygons = ArrayList<Poly3D>(512)

    fun addQuadWorld(
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        p3: Vec3,
        fillColor: Color,
        strokeColor: Color? = null,
        strokeWidth: Float = 1.1f,
    ) {
        addPolygonWorld(listOf(p0, p1, p2, p3), fillColor, strokeColor, strokeWidth)
    }

    fun addPolygonWorld(
        worldVerts: List<Vec3>,
        fillColor: Color,
        strokeColor: Color? = null,
        strokeWidth: Float = 1.1f,
    ) {
        val camVerts = worldVerts.map(camera::toCameraSpace)
        val clipped = clipNearPlane(camVerts, Camera3D.Z_NEAR)
        if (clipped.size < 3) return
        var sumZ = 0f
        for (v in clipped) sumZ += v.z
        polygons.add(
            Poly3D(
                camVertices = clipped,
                fillColor = fillColor,
                strokeColor = strokeColor,
                strokeWidth = strokeWidth,
                avgDepth = sumZ / clipped.size,
            ),
        )
    }

    fun render(scope: DrawScope) {
        polygons.sortByDescending { it.avgDepth }
        val path = Path()
        for (poly in polygons) {
            path.reset()
            val first = camera.project(poly.camVertices[0], width, height)
            path.moveTo(first.x, first.y)
            for (i in 1 until poly.camVertices.size) {
                val pt = camera.project(poly.camVertices[i], width, height)
                path.lineTo(pt.x, pt.y)
            }
            path.close()
            scope.drawPath(path, color = poly.fillColor)
            val stroke = poly.strokeColor
            if (stroke != null) {
                scope.drawPath(path, color = stroke, style = Stroke(width = poly.strokeWidth))
            }
        }
    }

    private fun clipNearPlane(verts: List<Vec3>, zNear: Float): List<Vec3> {
        if (verts.isEmpty()) return emptyList()
        var allInside = true
        var allOutside = true
        for (v in verts) {
            if (v.z < zNear) allInside = false else allOutside = false
        }
        if (allInside) return verts
        if (allOutside) return emptyList()

        val result = ArrayList<Vec3>(verts.size + 2)
        var prev = verts.last()
        var prevIn = prev.z >= zNear
        for (curr in verts) {
            val currIn = curr.z >= zNear
            if (currIn != prevIn) {
                val t = (zNear - prev.z) / (curr.z - prev.z)
                result.add(
                    Vec3(
                        x = prev.x + (curr.x - prev.x) * t,
                        y = prev.y + (curr.y - prev.y) * t,
                        z = zNear,
                    ),
                )
            }
            if (currIn) result.add(curr)
            prev = curr
            prevIn = currIn
        }
        return result
    }
}

@Composable
fun GripZero3DViewport(
    controller: WeftGameController,
    modifier: Modifier = Modifier,
) {
    var paused by remember(controller) { mutableStateOf(false) }
    var weatherPhase by remember { mutableFloatStateOf(0f) }
    var lastResultNotified by remember { mutableStateOf<StageOutcome>(StageOutcome.Running) }
    val simState by GripZeroRuntime.simulationState.collectAsState()

    DisposableEffect(controller) {
        val bridge = GripZeroBridge(
            controller = controller,
            onPauseChanged = { paused = it },
        )
        controller.attachBridge(bridge)
        controller.transitionTo(WeftGameState.Running)
        onDispose {
            // Controller.unload() invokes bridge.dispose() when leaving composition.
        }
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
        )
    }
}

fun DrawScope.draw3DDrivingFrame(
    sim: VehicleSimulationState,
    cameraMode: CameraMode,
    showVectors: Boolean,
    weatherPhase: Float,
) {
    val camera = buildCamera(sim, cameraMode, weatherPhase)

    drawSkyAndMountains(sim, camera)

    val roadScene = RenderSceneBuilder(camera, size.width, size.height)
    addRoadEnvironmentToScene(roadScene, sim)
    roadScene.render(this)

    val dynamicScene = RenderSceneBuilder(camera, size.width, size.height)
    addObstaclesAndFinishToScene(dynamicScene, sim)
    if (cameraMode == CameraMode.CHASE) {
        addVehicleMesh3D(dynamicScene, sim, showVectors)
    }
    dynamicScene.render(this)

    drawWeatherParticles(sim.stage.weather, weatherPhase, sim.speedKmh)
}

private fun buildCamera(
    sim: VehicleSimulationState,
    cameraMode: CameraMode,
    weatherPhase: Float,
): Camera3D {
    val roadHeading = sim.worldHeadingRad - sim.relHeadingRad
    // Chase camera blends road heading and car heading so oversteer visually swings the tail!
    val camHeading = if (cameraMode == CameraMode.CHASE) {
        roadHeading + sim.relHeadingRad * 0.42f
    } else {
        sim.worldHeadingRad
    }
    val shakeAmp = sim.impactShake * 0.14f
    val shakeX = sin(weatherPhase * 47f) * shakeAmp
    val shakeY = cos(weatherPhase * 61f) * shakeAmp * 0.6f

    return if (cameraMode == CameraMode.CHASE) {
        val backDist = if (sim.stage.vehicle.lengthM > 6f) 11.2f else 7.1f
        val camHeight = if (sim.stage.vehicle.lengthM > 6f) 4.4f else 2.85f
        Camera3D(
            position = Vec3(
                x = sim.worldX - sin(camHeading) * backDist + shakeX,
                y = sim.worldY + camHeight + shakeY,
                z = sim.worldZ - cos(camHeading) * backDist,
            ),
            yawRad = camHeading,
            pitchRad = 0.21f - sim.pitchRad * 0.35f,
            rollRad = sim.rollRad * 0.18f,
            fovDeg = 60f,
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
            fovDeg = 70f,
        )
    }
}

@Preview
@Composable
private fun GripZero3DViewportPreview() {
    val controller = remember { WeftGameController(WeftGameState.Running) }
    GripZero3DViewport(controller = controller)
}
