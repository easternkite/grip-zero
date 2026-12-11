package run.thespot.gripzero.engine

import androidx.compose.ui.graphics.Color
import run.thespot.gripzero.physics.VehicleClass
import run.thespot.gripzero.physics.VehicleSimulationState
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

internal fun addBox3D(
    scene: RenderSceneBuilder,
    baseCenter: Vec3,
    yawRad: Float,
    width: Float,
    height: Float,
    length: Float,
    topColor: Color,
    sideColor: Color,
    frontColor: Color = sideColor,
    rollRad: Float = 0f,
    pitchRad: Float = 0f,
) {
    val hw = width * 0.5f
    val hl = length * 0.5f

    fun transformLocal(lx: Float, ly: Float, lz: Float): Vec3 {
        // Apply roll (around Z), then pitch (around X), then yaw (around Y).
        val xr = lx * cos(rollRad) - ly * sin(rollRad)
        val yr = lx * sin(rollRad) + ly * cos(rollRad)

        val yp = yr * cos(pitchRad) - lz * sin(pitchRad)
        val zp = yr * sin(pitchRad) + lz * cos(pitchRad)

        val xw = xr * cos(yawRad) + zp * sin(yawRad)
        val zw = -xr * sin(yawRad) + zp * cos(yawRad)
        return Vec3(baseCenter.x + xw, baseCenter.y + yp, baseCenter.z + zw)
    }

    val bfl = transformLocal(-hw, 0f, hl)
    val bfr = transformLocal(hw, 0f, hl)
    val brr = transformLocal(hw, 0f, -hl)
    val brl = transformLocal(-hw, 0f, -hl)

    val tfl = transformLocal(-hw, height, hl)
    val tfr = transformLocal(hw, height, hl)
    val trr = transformLocal(hw, height, -hl)
    val trl = transformLocal(-hw, height, -hl)

    // Top face.
    scene.addQuadWorld(tfl, tfr, trr, trl, topColor, Color(0x44000000))
    // Left face.
    scene.addQuadWorld(brl, bfl, tfl, trl, sideColor, Color(0x44000000))
    // Right face.
    scene.addQuadWorld(bfr, brr, trr, tfr, sideColor, Color(0x44000000))
    // Rear face.
    scene.addQuadWorld(brl, brr, trr, trl, frontColor, Color(0x44000000))
    // Front face.
    scene.addQuadWorld(bfl, bfr, tfr, tfl, frontColor, Color(0x44000000))
}

internal fun addVehicleMesh3D(
    scene: RenderSceneBuilder,
    sim: VehicleSimulationState,
    showVectors: Boolean,
) {
    val spec = sim.stage.vehicle
    val pos = Vec3(sim.worldX, sim.worldY, sim.worldZ)
    val yaw = sim.worldHeadingRad
    val roll = sim.rollRad
    val pitch = sim.pitchRad

    val bodyColor = Color(spec.bodyColorHex)
    val shadeColor = Color(spec.accentColorHex)
    val darkTrim = Color(0xFF0F172A)
    val glassColor = Color(0xFF1E293B)

    // Contact shadow beneath chassis.
    val sinY = sin(yaw)
    val cosY = cos(yaw)
    val right = Vec3(cosY, 0f, -sinY)
    val fwd = Vec3(sinY, 0f, cosY)
    val shadowHw = spec.widthM * 0.56f
    val shadowHl = spec.lengthM * 0.52f
    scene.addQuadWorld(
        pos + Vec3(0f, 0.025f, 0f) - right * shadowHw - fwd * shadowHl,
        pos + Vec3(0f, 0.025f, 0f) + right * shadowHw - fwd * shadowHl,
        pos + Vec3(0f, 0.025f, 0f) + right * shadowHw + fwd * shadowHl,
        pos + Vec3(0f, 0.025f, 0f) - right * shadowHw + fwd * shadowHl,
        Color(0x77020617),
    )

    // Headlight cones cast onto road ahead.
    val beamStart = pos + fwd * (spec.lengthM * 0.5f) + Vec3(0f, 0.03f, 0f)
    val beamEnd = beamStart + fwd * 14f
    scene.addQuadWorld(
        beamStart - right * (spec.widthM * 0.38f),
        beamStart + right * (spec.widthM * 0.38f),
        beamEnd + right * (spec.widthM * 1.45f),
        beamEnd - right * (spec.widthM * 1.45f),
        Color(0x22FEF08A),
    )

    // 4 3D wheels (front pair pivots visibly with steering angle).
    val wheelRadius = if (spec.vehicleClass == VehicleClass.BUS) 0.44f else 0.32f
    val wheelWidth = if (spec.vehicleClass == VehicleClass.BUS) 0.32f else 0.25f
    val axleZ = spec.wheelbaseM * 0.45f
    val wheelX = spec.trackWidthM * 0.5f
    val wheelColor = Color(0xFF111827)

    val wheelOffsets = listOf(
        Triple(-wheelX, axleZ, yaw + sim.steerAngleRad),
        Triple(wheelX, axleZ, yaw + sim.steerAngleRad),
        Triple(-wheelX, -axleZ, yaw),
        Triple(wheelX, -axleZ, yaw),
    )
    for ((wx, wz, wYaw) in wheelOffsets) {
        val wPos = pos + right * wx + fwd * wz
        val highlight = when {
            (wz > 0f && sim.frontLocked) || (wz < 0f && sim.rearLocked) -> Color(0xFFEF4444)
            (wz > 0f && sim.frontSpinning) || (wz < 0f && sim.rearSpinning) -> Color(0xFFF59E0B)
            else -> wheelColor
        }
        addBox3D(
            scene = scene,
            baseCenter = wPos,
            yawRad = wYaw,
            width = wheelWidth,
            height = wheelRadius * 2f,
            length = wheelRadius * 2f,
            topColor = highlight,
            sideColor = highlight,
        )
    }

    // Main lower chassis.
    val clearance = wheelRadius * 0.55f
    val lowerHeight = when (spec.vehicleClass) {
        VehicleClass.BUS -> spec.heightM * 0.42f
        VehicleClass.SUV -> spec.heightM * 0.46f
        else -> spec.heightM * 0.45f
    }
    addBox3D(
        scene = scene,
        baseCenter = pos + Vec3(0f, clearance, 0f),
        yawRad = yaw,
        width = spec.widthM,
        height = lowerHeight,
        length = spec.lengthM,
        topColor = bodyColor,
        sideColor = shadeColor,
        frontColor = darkTrim,
        rollRad = roll,
        pitchRad = pitch,
    )

    // Upper cabin (proportionally differs for Sedan, Sports Coupe, SUV, and Bus).
    val cabinLength = when (spec.vehicleClass) {
        VehicleClass.BUS -> spec.lengthM * 0.94f
        VehicleClass.SUV -> spec.lengthM * 0.64f
        VehicleClass.SPORTS_COUPE -> spec.lengthM * 0.48f
        VehicleClass.SEDAN -> spec.lengthM * 0.54f
    }
    val cabinHeight = spec.heightM - lowerHeight - clearance
    val cabinShiftFwd = when (spec.vehicleClass) {
        VehicleClass.BUS -> 0f
        VehicleClass.SUV -> -spec.lengthM * 0.08f
        else -> -spec.lengthM * 0.06f
    }
    addBox3D(
        scene = scene,
        baseCenter = pos + Vec3(0f, clearance + lowerHeight, 0f) + fwd * cabinShiftFwd,
        yawRad = yaw,
        width = spec.widthM * (if (spec.vehicleClass == VehicleClass.BUS) 0.96f else 0.84f),
        height = cabinHeight,
        length = cabinLength,
        topColor = bodyColor,
        sideColor = glassColor,
        frontColor = glassColor,
        rollRad = roll,
        pitchRad = pitch,
    )

    // Glowing brake lights at rear bumper.
    val brakeActive = sim.brakeApplied > 0.05f || sim.frontLocked || sim.rearLocked
    val tailColor = if (brakeActive) Color(0xFFFF2D2D) else Color(0xFF991B1B)
    val rearBase = pos - fwd * (spec.lengthM * 0.505f) + Vec3(0f, clearance + lowerHeight * 0.52f, 0f)
    addBox3D(
        scene = scene,
        baseCenter = rearBase - right * (spec.widthM * 0.34f),
        yawRad = yaw,
        width = 0.34f,
        height = 0.16f,
        length = 0.08f,
        topColor = tailColor,
        sideColor = tailColor,
        frontColor = tailColor,
        rollRad = roll,
        pitchRad = pitch,
    )
    addBox3D(
        scene = scene,
        baseCenter = rearBase + right * (spec.widthM * 0.34f),
        yawRad = yaw,
        width = 0.34f,
        height = 0.16f,
        length = 0.08f,
        topColor = tailColor,
        sideColor = tailColor,
        frontColor = tailColor,
        rollRad = roll,
        pitchRad = pitch,
    )

    // Optional slip direction vector flag above rear trunk when sliding significantly.
    if (showVectors && abs(sim.slipAngleDeg) > 8f) {
        val indicatorColor = if (sim.handlingState.isHazard) Color(0xFFEF4444) else Color(0xFF38BDF8)
        val slipDir = if (sim.slipAngleDeg > 0f) 1f else -1f
        val topAnchor = pos + Vec3(0f, spec.heightM + 0.35f, 0f)
        scene.addQuadWorld(
            topAnchor,
            topAnchor + right * (slipDir * 0.9f),
            topAnchor + right * (slipDir * 0.9f) + Vec3(0f, 0.14f, 0f),
            topAnchor + Vec3(0f, 0.14f, 0f),
            indicatorColor,
        )
    }
}
