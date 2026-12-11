package run.thespot.gripzero.physics

import kotlinx.serialization.Serializable

/** Drivetrain layout determining which axle(s) receive engine torque and engine braking. */
@Serializable
enum class Drivetrain(val labelKo: String, val shortCode: String) {
    FWD("전륜구동", "FWD"),
    RWD("후륜구동", "RWD"),
    AWD("사륜구동", "AWD"),
}

/** Vehicle body class, mapped to inspected Kenney car-kit 3D model proportions. */
@Serializable
enum class VehicleClass(
    val labelKo: String,
    val modelAssetName: String,
) {
    SEDAN("세단", "sedan.glb"),
    SPORTS_COUPE("스포츠 쿠페", "sedan-sports.glb"),
    SUV("SUV", "suv.glb"),
    BUS("시내버스", "delivery.glb"),
}

/**
 * Physical specification for each playable vehicle.
 *
 * Proportions reflect inspected Kenney `car-kit` `.glb` bounding boxes scaled to realistic
 * road-vehicle dimensions while preserving exact axle/height ratios.
 */
@Serializable
data class VehicleSpec(
    val id: String,
    val nameKo: String,
    val vehicleClass: VehicleClass,
    val drivetrain: Drivetrain,
    val massKg: Float,
    val wheelbaseM: Float,
    val trackWidthM: Float,
    val lengthM: Float,
    val widthM: Float,
    val heightM: Float,
    val cgHeightM: Float,
    val frontWeightRatio: Float,
    val maxEngineTorqueNm: Float,
    val maxBrakeForceN: Float,
    val yawInertiaKgM2: Float,
    val gearRatios: List<Float>,
    val finalDriveRatio: Float,
    val maxSteerAngleDeg: Float,
    val rollStiffness: Float,
    val engineBrakeFactor: Float,
    val bodyColorHex: Long,
    val accentColorHex: Long,
) {
    val maxSteerAngleRad: Float
        get() = (maxSteerAngleDeg * kotlin.math.PI / 180.0).toFloat()

    val frontTorqueShare: Float
        get() = when (drivetrain) {
            Drivetrain.FWD -> 1.0f
            Drivetrain.RWD -> 0.0f
            Drivetrain.AWD -> 0.42f
        }

    val rearTorqueShare: Float
        get() = 1.0f - frontTorqueShare
}

object VehicleCatalog {
    val FWD_SEDAN = VehicleSpec(
        id = "fwd_sedan",
        nameKo = "알파 세단 (FWD)",
        vehicleClass = VehicleClass.SEDAN,
        drivetrain = Drivetrain.FWD,
        massKg = 1380f,
        wheelbaseM = 2.68f,
        trackWidthM = 1.56f,
        lengthM = 4.35f,
        widthM = 1.84f,
        heightM = 1.46f,
        cgHeightM = 0.52f,
        frontWeightRatio = 0.61f,
        maxEngineTorqueNm = 245f,
        maxBrakeForceN = 14800f,
        yawInertiaKgM2 = 2250f,
        gearRatios = listOf(3.55f, 2.15f, 1.45f, 1.05f, 0.82f),
        finalDriveRatio = 3.9f,
        maxSteerAngleDeg = 34f,
        rollStiffness = 1.0f,
        engineBrakeFactor = 1.15f,
        bodyColorHex = 0xFF38BDF8,
        accentColorHex = 0xFF0284C7,
    )

    val RWD_COUPE = VehicleSpec(
        id = "rwd_coupe",
        nameKo = "아펙스 쿠페 (RWD)",
        vehicleClass = VehicleClass.SPORTS_COUPE,
        drivetrain = Drivetrain.RWD,
        massKg = 1440f,
        wheelbaseM = 2.64f,
        trackWidthM = 1.62f,
        lengthM = 4.38f,
        widthM = 1.86f,
        heightM = 1.28f,
        cgHeightM = 0.44f,
        frontWeightRatio = 0.51f,
        maxEngineTorqueNm = 390f,
        maxBrakeForceN = 16200f,
        yawInertiaKgM2 = 2320f,
        gearRatios = listOf(3.62f, 2.24f, 1.52f, 1.12f, 0.86f),
        finalDriveRatio = 3.73f,
        maxSteerAngleDeg = 38f,
        rollStiffness = 1.35f,
        engineBrakeFactor = 1.25f,
        bodyColorHex = 0xFFF97316,
        accentColorHex = 0xFFEA580C,
    )

    val AWD_SUV = VehicleSpec(
        id = "awd_suv",
        nameKo = "노르딕 SUV (AWD)",
        vehicleClass = VehicleClass.SUV,
        drivetrain = Drivetrain.AWD,
        massKg = 2180f,
        wheelbaseM = 2.86f,
        trackWidthM = 1.68f,
        lengthM = 4.78f,
        widthM = 1.96f,
        heightM = 1.76f,
        cgHeightM = 0.78f,
        frontWeightRatio = 0.54f,
        maxEngineTorqueNm = 420f,
        maxBrakeForceN = 21500f,
        yawInertiaKgM2 = 3850f,
        gearRatios = listOf(3.85f, 2.38f, 1.56f, 1.12f, 0.84f),
        finalDriveRatio = 4.05f,
        maxSteerAngleDeg = 33f,
        rollStiffness = 0.72f,
        engineBrakeFactor = 1.38f,
        bodyColorHex = 0xFF10B981,
        accentColorHex = 0xFF059669,
    )

    val RWD_BUS = VehicleSpec(
        id = "rwd_bus",
        nameKo = "메트로 시내버스 (RWD)",
        vehicleClass = VehicleClass.BUS,
        drivetrain = Drivetrain.RWD,
        massKg = 11200f,
        wheelbaseM = 5.45f,
        trackWidthM = 2.12f,
        lengthM = 8.80f,
        widthM = 2.42f,
        heightM = 2.95f,
        cgHeightM = 1.22f,
        frontWeightRatio = 0.44f,
        maxEngineTorqueNm = 1180f,
        maxBrakeForceN = 64000f,
        yawInertiaKgM2 = 42000f,
        gearRatios = listOf(4.65f, 2.85f, 1.82f, 1.25f, 0.92f),
        finalDriveRatio = 4.55f,
        maxSteerAngleDeg = 35f,
        rollStiffness = 0.56f,
        engineBrakeFactor = 1.65f,
        bodyColorHex = 0xFFEAB308,
        accentColorHex = 0xFFCA8A04,
    )
}
