package run.thespot.gripzero.physics

import kotlinx.serialization.Serializable

/** Driver-selectable transmission mode. */
@Serializable
enum class TransmissionMode(val labelKo: String) {
    AUTO("AUTO"),
    MANUAL("MANUAL"),
}

/** Gear selector positions across Auto (P/R/N/D) and Manual (M1-M5). */
@Serializable
enum class GearPosition(val displayCode: String, val forwardGearIndex: Int?) {
    P("P", null),
    R("R", null),
    N("N", null),
    D("D", 1),
    M1("M1", 1),
    M2("M2", 2),
    M3("M3", 3),
    M4("M4", 4),
    M5("M5", 5),
    ;

    val isManual: Boolean
        get() = forwardGearIndex != null && this != D

    val isNeutral: Boolean
        get() = this == N

    companion object {
        fun manualGear(index: Int): GearPosition = when (index.coerceIn(1, 5)) {
            1 -> M1
            2 -> M2
            3 -> M3
            4 -> M4
            else -> M5
        }
    }
}

/** Live gearbox telemetry exposed to the physics step and cockpit HUD. */
@Serializable
data class TransmissionState(
    val mode: TransmissionMode,
    val selector: GearPosition,
    val activeForwardGear: Int,
    val rpm: Float,
    val engineBrakeForceN: Float,
    val shiftLockImpulse: Float = 0f,
) {
    val displayLabel: String
        get() = when {
            selector == GearPosition.D -> "D$activeForwardGear"
            else -> selector.displayCode
        }
}

object TransmissionLogic {
    private const val IDLE_RPM = 900f
    private const val MAX_RPM = 7200f
    private const val WHEEL_RADIUS_M = 0.34f

    fun estimateRpm(speedMs: Float, gearIndex: Int, spec: VehicleSpec): Float {
        val ratio = spec.gearRatios[(gearIndex - 1).coerceIn(0, spec.gearRatios.lastIndex)] * spec.finalDriveRatio
        val wheelRpm = (kotlin.math.abs(speedMs) / (2f * kotlin.math.PI.toFloat() * WHEEL_RADIUS_M)) * 60f
        return (IDLE_RPM + wheelRpm * ratio * 0.92f).coerceIn(IDLE_RPM, MAX_RPM)
    }

    fun stepTransmission(
        current: TransmissionState,
        speedMs: Float,
        throttle: Float,
        spec: VehicleSpec,
    ): TransmissionState {
        if (current.selector == GearPosition.P || current.selector == GearPosition.N) {
            val targetRpm = (IDLE_RPM + throttle * 2800f).coerceIn(IDLE_RPM, MAX_RPM)
            return current.copy(
                rpm = current.rpm + (targetRpm - current.rpm) * 0.18f,
                engineBrakeForceN = 0f,
                shiftLockImpulse = 0f,
            )
        }

        if (current.selector == GearPosition.R) {
            val rpm = estimateRpm(speedMs, 1, spec)
            return current.copy(rpm = rpm, engineBrakeForceN = 0f, shiftLockImpulse = 0f)
        }

        var gearIdx = current.activeForwardGear.coerceIn(1, spec.gearRatios.size)
        if (current.mode == TransmissionMode.AUTO && current.selector == GearPosition.D) {
            val rpmForCurrent = estimateRpm(speedMs, gearIdx, spec)
            val upshiftRpm = 3900f + throttle * 1600f
            val downshiftRpm = 1750f
            if (rpmForCurrent > upshiftRpm && gearIdx < spec.gearRatios.size) {
                gearIdx += 1
            } else if (rpmForCurrent < downshiftRpm && gearIdx > 1) {
                gearIdx -= 1
            }
        } else if (current.selector.forwardGearIndex != null) {
            gearIdx = current.selector.forwardGearIndex
        }

        val rpm = estimateRpm(speedMs, gearIdx, spec)
        val ratio = spec.gearRatios[gearIdx - 1]
        // Engine braking acts only when off-throttle above idle, strongest in Manual low gears (M1-M3).
        val offThrottle = (1f - throttle * 2.5f).coerceIn(0f, 1f)
        val modeMultiplier = if (current.mode == TransmissionMode.MANUAL) 1.0f else 0.28f
        val excessRpmNorm = ((rpm - 1400f) / (MAX_RPM - 1400f)).coerceIn(0f, 1.15f)
        val speedFactor = (speedMs / 4.0f).coerceIn(0f, 1f)
        // Base compression drag scaled to vehicle mass so Bus/SUV engine braking feels appropriately weighty.
        val engineBrakeForce = spec.massKg * 1.15f * ratio * 0.56f *
            spec.engineBrakeFactor * excessRpmNorm * offThrottle * modeMultiplier * speedFactor

        val shiftLock = if (current.mode == TransmissionMode.MANUAL && rpm > 6400f && offThrottle > 0.5f) {
            (rpm - 6400f) / 800f
        } else {
            0f
        }

        return current.copy(
            activeForwardGear = gearIdx,
            rpm = rpm,
            engineBrakeForceN = engineBrakeForce,
            shiftLockImpulse = shiftLock,
        )
    }
}
