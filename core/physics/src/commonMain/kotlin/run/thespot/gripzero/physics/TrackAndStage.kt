package run.thespot.gripzero.physics

import kotlinx.serialization.Serializable
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/** Road surface friction profile. */
@Serializable
enum class SurfaceType(
    val frictionMu: Float,
    val labelKo: String,
) {
    DRY_ASPHALT(1.00f, "마른 아스팔트"),
    WET_ASPHALT(0.60f, "젖은 노면"),
    PACKED_SNOW(0.34f, "압설 도로"),
    BLACK_ICE(0.14f, "블랙아이스"),
}

/** Atmospheric visual effect for the 3D scene. */
@Serializable
enum class WeatherKind(val labelKo: String) {
    CLEAR_FROST("혹한 빙판"),
    SNOWFALL("강설"),
    HEAVY_RAIN("폭우"),
    BLIZZARD("눈보라"),
}

/** Category filter used on the stage selection screen. */
@Serializable
enum class StageCategory(val labelKo: String) {
    ALL("전체"),
    BLACK_ICE("빙판 탈출"),
    CORNERING("언더/오버스티어"),
    HEAVY_VEHICLE("대형/고중심"),
}

/** Static obstacle or hazard placed along the road. */
@Serializable
enum class ObstacleKind(val isFatalCollision: Boolean, val labelKo: String) {
    TRAFFIC_CONE(false, "라바콘"),
    ROAD_BARRIER(true, "공사 방호벽"),
    STOPPED_CAR(true, "정차 사고차량"),
}

@Serializable
data class TrackObstacle(
    val id: String,
    val sDistance: Float,
    val lateralOffset: Float,
    val widthM: Float,
    val lengthM: Float,
    val kind: ObstacleKind,
)

/**
 * Longitudinal track segment defined by signed curvature (1/radius, + right, - left)
 * and slope grade (tan angle, negative = downhill).
 */
@Serializable
data class TrackSegment(
    val startM: Float,
    val endM: Float,
    val curvature: Float,
    val slopeGrade: Float,
    val surface: SurfaceType,
    val roadHalfWidthM: Float = 4.6f,
    val lateralIceBias: Float = 0f,
)

@Serializable
data class StageDefinition(
    val id: String,
    val number: Int,
    val titleKo: String,
    val subtitleKo: String,
    val hazardTagKo: String,
    val category: StageCategory,
    val vehicle: VehicleSpec,
    val initialSpeedKmh: Float,
    val initialMode: TransmissionMode,
    val initialGear: GearPosition,
    val initialYawOffsetDeg: Float,
    val initialYawRateDegPerSec: Float,
    val initialLateralOffsetM: Float,
    val finishDistanceM: Float,
    val parTimeSec: Float,
    val targetTime3StarSec: Float,
    val maxSafeSlipDeg: Float,
    val weather: WeatherKind,
    val briefingKo: String,
    val recommendedTechniqueKo: String,
    val segments: List<TrackSegment>,
    val obstacles: List<TrackObstacle>,
)

/** Evaluated 3D pose on the road centerline at longitudinal distance [sDistance]. */
data class RoadSample(
    val x: Float,
    val y: Float,
    val z: Float,
    val headingRad: Float,
    val slopeGrade: Float,
    val curvature: Float,
    val surface: SurfaceType,
    val roadHalfWidthM: Float,
)

object TrackSpline {
    fun segmentAt(stage: StageDefinition, sDistance: Float): TrackSegment {
        val clamped = sDistance.coerceAtLeast(0f)
        return stage.segments.firstOrNull { clamped >= it.startM && clamped < it.endM }
            ?: stage.segments.last()
    }

    /**
     * Integrates the stage centerline up to [sDistance] in small deterministic steps
     * so both physics and 3D road rendering share the exact same world coordinates.
     */
    fun sampleAt(stage: StageDefinition, sDistance: Float): RoadSample {
        val targetS = sDistance.coerceAtLeast(-10f)
        val stepM = 2.0f
        var s = 0f
        var x = 0f
        var y = 0f
        var z = 0f
        var heading = 0f

        if (targetS < 0f) {
            val first = stage.segments.first()
            return RoadSample(
                x = 0f,
                y = targetS * first.slopeGrade,
                z = targetS,
                headingRad = 0f,
                slopeGrade = first.slopeGrade,
                curvature = first.curvature,
                surface = first.surface,
                roadHalfWidthM = first.roadHalfWidthM,
            )
        }

        while (s < targetS) {
            val ds = minOf(stepM, targetS - s)
            val seg = segmentAt(stage, s)
            val midHeading = heading + seg.curvature * ds * 0.5f
            x += sin(midHeading) * ds
            z += cos(midHeading) * ds
            y += seg.slopeGrade * ds
            heading += seg.curvature * ds
            s += ds
        }

        val endSeg = segmentAt(stage, targetS)
        return RoadSample(
            x = x,
            y = y,
            z = z,
            headingRad = heading,
            slopeGrade = endSeg.slopeGrade,
            curvature = endSeg.curvature,
            surface = endSeg.surface,
            roadHalfWidthM = endSeg.roadHalfWidthM,
        )
    }
}

object StageCatalog {
    val stages: List<StageDefinition> = listOf(
        StageDefinition(
            id = "stage_1_ice_bridge",
            number = 1,
            titleKo = "블랙아이스 교량 회피",
            subtitleKo = "전륜 세단 · 빙판 위 급제동 금지 & 중립(N) 조향 탈출",
            hazardTagKo = "BLACK ICE · μ 0.14",
            category = StageCategory.BLACK_ICE,
            vehicle = VehicleCatalog.FWD_SEDAN,
            initialSpeedKmh = 72f,
            initialMode = TransmissionMode.AUTO,
            initialGear = GearPosition.D,
            initialYawOffsetDeg = 3.5f,
            initialYawRateDegPerSec = 4f,
            initialLateralOffsetM = 0.8f,
            finishDistanceM = 240f,
            parTimeSec = 17f,
            targetTime3StarSec = 14.2f,
            maxSafeSlipDeg = 18f,
            weather = WeatherKind.CLEAR_FROST,
            briefingKo = "시속 72km로 투명 빙판 교량에 진입했습니다. 앞차선 정차 사고차량을 피해야 합니다. 빙판 위에서 브레이크를 밟으면 바퀴가 잠겨 조향이 먹통이 됩니다!",
            recommendedTechniqueKo = "페달에서 발을 떼거나 기어를 N(중립)으로 두어 타이어 그립 100%를 조향에 양보한 뒤 부드럽게 왼쪽으로 회피하세요.",
            segments = listOf(
                TrackSegment(0f, 12f, curvature = 0f, slopeGrade = 0f, surface = SurfaceType.WET_ASPHALT),
                TrackSegment(12f, 195f, curvature = -0.0022f, slopeGrade = 0f, surface = SurfaceType.BLACK_ICE),
                TrackSegment(195f, 260f, curvature = 0f, slopeGrade = 0f, surface = SurfaceType.WET_ASPHALT),
            ),
            obstacles = listOf(
                TrackObstacle("s1_cone1", sDistance = 78f, lateralOffset = 1.9f, widthM = 0.55f, lengthM = 0.55f, kind = ObstacleKind.TRAFFIC_CONE),
                TrackObstacle("s1_car1", sDistance = 122f, lateralOffset = 1.3f, widthM = 1.95f, lengthM = 4.2f, kind = ObstacleKind.STOPPED_CAR),
                TrackObstacle("s1_barrier", sDistance = 172f, lateralOffset = -1.6f, widthM = 2.2f, lengthM = 1.2f, kind = ObstacleKind.ROAD_BARRIER),
            ),
        ),
        StageDefinition(
            id = "stage_2_ice_descent",
            number = 2,
            titleKo = "대관령 빙판 내리막",
            subtitleKo = "고중심 SUV · 수동(M) 저단 엔진브레이크 감속",
            hazardTagKo = "내리막 -6% · 수동 저단",
            category = StageCategory.BLACK_ICE,
            vehicle = VehicleCatalog.AWD_SUV,
            initialSpeedKmh = 68f,
            initialMode = TransmissionMode.AUTO,
            initialGear = GearPosition.D,
            initialYawOffsetDeg = 0f,
            initialYawRateDegPerSec = 0f,
            initialLateralOffsetM = 0f,
            finishDistanceM = 270f,
            parTimeSec = 22f,
            targetTime3StarSec = 18.5f,
            maxSafeSlipDeg = 16f,
            weather = WeatherKind.SNOWFALL,
            briefingKo = "경사도 -6% 내리막 블랙아이스 구간입니다. 중립(N)이나 자동 D단은 중력 가속으로 속도가 계속 붙고, 풋브레이크는 즉시 바퀴가 잠깁니다.",
            recommendedTechniqueKo = "변속기를 MANUAL로 전환해 M3 → M2로 순차 저단 변속하며 엔진브레이크로 감속해 시케인 장애물을 통과하세요.",
            segments = listOf(
                TrackSegment(0f, 12f, curvature = 0f, slopeGrade = -0.05f, surface = SurfaceType.PACKED_SNOW),
                TrackSegment(12f, 80f, curvature = 0f, slopeGrade = -0.075f, surface = SurfaceType.BLACK_ICE),
                TrackSegment(80f, 210f, curvature = 0.0042f, slopeGrade = -0.06f, surface = SurfaceType.BLACK_ICE),
                TrackSegment(210f, 290f, curvature = -0.0030f, slopeGrade = -0.03f, surface = SurfaceType.PACKED_SNOW),
            ),
            obstacles = listOf(
                TrackObstacle("s2_bar1", sDistance = 96f, lateralOffset = -1.8f, widthM = 2.3f, lengthM = 1.2f, kind = ObstacleKind.ROAD_BARRIER),
                TrackObstacle("s2_cone1", sDistance = 142f, lateralOffset = 0.2f, widthM = 0.55f, lengthM = 0.55f, kind = ObstacleKind.TRAFFIC_CONE),
                TrackObstacle("s2_car1", sDistance = 186f, lateralOffset = 1.8f, widthM = 2.0f, lengthM = 4.2f, kind = ObstacleKind.STOPPED_CAR),
            ),
        ),
        StageDefinition(
            id = "stage_3_wet_understeer",
            number = 3,
            titleKo = "폭우 헤어핀 언더스티어",
            subtitleKo = "전륜 세단 · 악셀 오프 하중이동으로 언더스티어 탈출",
            hazardTagKo = "급커브 · UNDERSTEER",
            category = StageCategory.CORNERING,
            vehicle = VehicleCatalog.FWD_SEDAN,
            initialSpeedKmh = 82f,
            initialMode = TransmissionMode.MANUAL,
            initialGear = GearPosition.M4,
            initialYawOffsetDeg = 0f,
            initialYawRateDegPerSec = 0f,
            initialLateralOffsetM = -1.4f,
            finishDistanceM = 250f,
            parTimeSec = 18.5f,
            targetTime3StarSec = 15.6f,
            maxSafeSlipDeg = 17f,
            weather = WeatherKind.HEAVY_RAIN,
            briefingKo = "젖은 아스팔트 우측 급커브에 오버스피드로 진입했습니다. 전륜구동 차량에서 가속 페달을 계속 밟으면 앞바퀴 그립이 무너져 바깥쪽 가드레일로 밀리는 언더스티어가 발생합니다.",
            recommendedTechniqueKo = "즉시 악셀을 떼어 앞바퀴로 하중을 옮기고, M3→M2 저단 변속과 과도하지 않은 스티어링 각도로 코너 안쪽을 파고드세요.",
            segments = listOf(
                TrackSegment(0f, 45f, curvature = 0f, slopeGrade = 0f, surface = SurfaceType.WET_ASPHALT),
                TrackSegment(45f, 165f, curvature = 0.0175f, slopeGrade = -0.02f, surface = SurfaceType.WET_ASPHALT),
                TrackSegment(165f, 270f, curvature = -0.0045f, slopeGrade = 0f, surface = SurfaceType.WET_ASPHALT),
            ),
            obstacles = listOf(
                TrackObstacle("s3_cone1", sDistance = 88f, lateralOffset = 2.7f, widthM = 0.55f, lengthM = 0.55f, kind = ObstacleKind.TRAFFIC_CONE),
                TrackObstacle("s3_bar1", sDistance = 148f, lateralOffset = -2.1f, widthM = 2.2f, lengthM = 1.2f, kind = ObstacleKind.ROAD_BARRIER),
                TrackObstacle("s3_cone2", sDistance = 202f, lateralOffset = 1.5f, widthM = 0.55f, lengthM = 0.55f, kind = ObstacleKind.TRAFFIC_CONE),
            ),
        ),
        StageDefinition(
            id = "stage_4_rwd_oversteer",
            number = 4,
            titleKo = "빙판 코너 오버스티어",
            subtitleKo = "후륜 쿠페 · 리어 슬립 카운터스티어 복구",
            hazardTagKo = "후륜 RWD · OVERSTEER",
            category = StageCategory.CORNERING,
            vehicle = VehicleCatalog.RWD_COUPE,
            initialSpeedKmh = 76f,
            initialMode = TransmissionMode.MANUAL,
            initialGear = GearPosition.M3,
            initialYawOffsetDeg = -13f,
            initialYawRateDegPerSec = -22f,
            initialLateralOffsetM = 0.6f,
            finishDistanceM = 260f,
            parTimeSec = 17.5f,
            targetTime3StarSec = 14.5f,
            maxSafeSlipDeg = 25f,
            weather = WeatherKind.CLEAR_FROST,
            briefingKo = "후륜 스포츠 쿠페의 뒷바퀴가 부분 결빙 구간을 밟아 차체 뒤쪽이 미끄러지는 오버스티어가 시작되었습니다! 여기서 패닉 브레이크를 밟으면 즉시 스핀합니다.",
            recommendedTechniqueKo = "미끄러지는 방향(왼쪽)으로 스티어링 휠을 꺾는 카운터스티어를 유지하고, 악셀을 부드럽게 조절하거나 잠시 N으로 스핀 모멘텀을 끊어내세요.",
            segments = listOf(
                TrackSegment(0f, 115f, curvature = -0.0125f, slopeGrade = 0f, surface = SurfaceType.BLACK_ICE),
                TrackSegment(115f, 195f, curvature = 0.0095f, slopeGrade = 0f, surface = SurfaceType.PACKED_SNOW),
                TrackSegment(195f, 280f, curvature = 0f, slopeGrade = 0f, surface = SurfaceType.WET_ASPHALT),
            ),
            obstacles = listOf(
                TrackObstacle("s4_cone1", sDistance = 82f, lateralOffset = -2.2f, widthM = 0.55f, lengthM = 0.55f, kind = ObstacleKind.TRAFFIC_CONE),
                TrackObstacle("s4_car1", sDistance = 162f, lateralOffset = 1.9f, widthM = 1.95f, lengthM = 4.2f, kind = ObstacleKind.STOPPED_CAR),
                TrackObstacle("s4_cone2", sDistance = 215f, lateralOffset = -1.2f, widthM = 0.55f, lengthM = 0.55f, kind = ObstacleKind.TRAFFIC_CONE),
            ),
        ),
        StageDefinition(
            id = "stage_5_snow_bus",
            number = 5,
            titleKo = "폭설 시내버스 팬듈럼",
            subtitleKo = "대형 후륜 버스 · 고하중 롤링 & 긴 휠베이스 제어",
            hazardTagKo = "11.2톤 버스 · BLIZZARD",
            category = StageCategory.HEAVY_VEHICLE,
            vehicle = VehicleCatalog.RWD_BUS,
            initialSpeedKmh = 58f,
            initialMode = TransmissionMode.AUTO,
            initialGear = GearPosition.D,
            initialYawOffsetDeg = 4f,
            initialYawRateDegPerSec = 5f,
            initialLateralOffsetM = 0f,
            finishDistanceM = 280f,
            parTimeSec = 25f,
            targetTime3StarSec = 21.5f,
            maxSafeSlipDeg = 15f,
            weather = WeatherKind.BLIZZARD,
            briefingKo = "눈보라 속 압설 내리막에 진입한 11.2톤 후륜 버스입니다. 높은 무게중심과 긴 차체 때문에 한 번 흔들리면 큰 진자(팬듈럼) 현상이 발생합니다.",
            recommendedTechniqueKo = "초반에 MANUAL M2로 내려 엔진브레이크로 속도를 낮추고, 큰 조작 대신 미리 부드럽게 조향하며 꼬리가 흐르면 차분히 카운터를 치세요.",
            segments = listOf(
                TrackSegment(0f, 80f, curvature = 0.0055f, slopeGrade = -0.05f, surface = SurfaceType.PACKED_SNOW, roadHalfWidthM = 5.1f),
                TrackSegment(80f, 180f, curvature = -0.0085f, slopeGrade = -0.06f, surface = SurfaceType.BLACK_ICE, roadHalfWidthM = 5.1f),
                TrackSegment(180f, 300f, curvature = 0.0040f, slopeGrade = -0.02f, surface = SurfaceType.PACKED_SNOW, roadHalfWidthM = 5.1f),
            ),
            obstacles = listOf(
                TrackObstacle("s5_bar1", sDistance = 108f, lateralOffset = 2.3f, widthM = 2.2f, lengthM = 1.2f, kind = ObstacleKind.ROAD_BARRIER),
                TrackObstacle("s5_car1", sDistance = 205f, lateralOffset = -2.1f, widthM = 2.0f, lengthM = 4.2f, kind = ObstacleKind.STOPPED_CAR),
                TrackObstacle("s5_cone1", sDistance = 248f, lateralOffset = 1.4f, widthM = 0.55f, lengthM = 0.55f, kind = ObstacleKind.TRAFFIC_CONE),
            ),
        ),
        StageDefinition(
            id = "stage_6_alpine_gauntlet",
            number = 6,
            titleKo = "한계령 복합 빙판 탈출",
            subtitleKo = "후륜 쿠페 · 내리막 블랙아이스 + 급커브 복합 파이널",
            hazardTagKo = "EXTREME FINAL · 복합",
            category = StageCategory.HEAVY_VEHICLE,
            vehicle = VehicleCatalog.RWD_COUPE,
            initialSpeedKmh = 84f,
            initialMode = TransmissionMode.MANUAL,
            initialGear = GearPosition.M4,
            initialYawOffsetDeg = 8f,
            initialYawRateDegPerSec = 14f,
            initialLateralOffsetM = -0.7f,
            finishDistanceM = 340f,
            parTimeSec = 24f,
            targetTime3StarSec = 20.5f,
            maxSafeSlipDeg = 22f,
            weather = WeatherKind.BLIZZARD,
            briefingKo = "최종 시험입니다. 내리막 블랙아이스, 젖은 급커브 언더스티어 구간, 그리고 빙판 오버스티어 탈출구가 연달아 이어집니다.",
            recommendedTechniqueKo = "내리막은 M2 엔진브레이크, 코너 직전엔 하중이동 & N(중립) 슬라이드 회피, 탈출 시엔 카운터스티어와 절제된 악셀을 총동원하세요.",
            segments = listOf(
                TrackSegment(0f, 95f, curvature = 0.006f, slopeGrade = -0.08f, surface = SurfaceType.BLACK_ICE),
                TrackSegment(95f, 200f, curvature = 0.0155f, slopeGrade = -0.02f, surface = SurfaceType.WET_ASPHALT),
                TrackSegment(200f, 295f, curvature = -0.0130f, slopeGrade = 0f, surface = SurfaceType.BLACK_ICE),
                TrackSegment(295f, 360f, curvature = 0f, slopeGrade = 0f, surface = SurfaceType.PACKED_SNOW),
            ),
            obstacles = listOf(
                TrackObstacle("s6_car1", sDistance = 76f, lateralOffset = -1.9f, widthM = 1.95f, lengthM = 4.2f, kind = ObstacleKind.STOPPED_CAR),
                TrackObstacle("s6_bar1", sDistance = 168f, lateralOffset = 2.1f, widthM = 2.2f, lengthM = 1.2f, kind = ObstacleKind.ROAD_BARRIER),
                TrackObstacle("s6_car2", sDistance = 252f, lateralOffset = -1.8f, widthM = 1.95f, lengthM = 4.2f, kind = ObstacleKind.STOPPED_CAR),
                TrackObstacle("s6_cone1", sDistance = 305f, lateralOffset = 1.1f, widthM = 0.55f, lengthM = 0.55f, kind = ObstacleKind.TRAFFIC_CONE),
            ),
        ),
    )

    fun findById(id: String): StageDefinition =
        stages.firstOrNull { it.id == id } ?: stages.first()

    fun nextAfter(id: String): StageDefinition? {
        val idx = stages.indexOfFirst { it.id == id }
        return if (idx in 0 until stages.lastIndex) stages[idx + 1] else null
    }
}
