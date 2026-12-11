package run.thespot.gripzero.feature.home

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import run.thespot.gripzero.physics.StageCatalog
import run.thespot.gripzero.physics.StageCategory
import run.thespot.gripzero.physics.StageDefinition
import run.thespot.gripzero.ui.GripZeroIcons
import run.thespot.gripzero.ui.StageRecord
import run.thespot.weft.core.Weft
import run.thespot.weft.core.WeftApp
import run.thespot.weft.core.designsystem.LocalWeftTheme
import run.thespot.weft.core.designsystem.WeftAnnotatedText
import run.thespot.weft.core.designsystem.WeftButton
import run.thespot.weft.core.designsystem.WeftButtonVariant
import run.thespot.weft.core.designsystem.WeftCard
import run.thespot.weft.core.designsystem.WeftChip
import run.thespot.weft.core.designsystem.WeftDivider
import run.thespot.weft.core.designsystem.WeftListItem
import run.thespot.weft.core.designsystem.WeftScaffold
import run.thespot.weft.core.designsystem.WeftSurface
import run.thespot.weft.core.designsystem.WeftText
import run.thespot.weft.core.designsystem.WeftTextRole
import run.thespot.weft.core.designsystem.WeftThemeProvider
import run.thespot.weft.core.designsystem.WeftTopBar
import run.thespot.weft.designsystem.montage.koin.MontageDesignSystemWeftContribution

@Composable
fun StageSelectScreen(
    records: Map<String, StageRecord>,
    offlineMode: Boolean,
    onSelectStage: (String) -> Unit,
) {
    val theme = LocalWeftTheme.current
    val spacing = theme.spacing
    val colors = theme.colors

    var selectedCategory by rememberSaveable { mutableStateOf(StageCategory.ALL) }
    var guideExpanded by rememberSaveable { mutableStateOf(false) }

    val totalStars = records.values.sumOf { it.bestStars }
    val maxStars = StageCatalog.stages.size * 3
    val recommendedStage = StageCatalog.stages.firstOrNull { (records[it.id]?.bestStars ?: 0) == 0 }
        ?: StageCatalog.stages.first()

    val visibleStages = if (selectedCategory == StageCategory.ALL) {
        StageCatalog.stages
    } else {
        StageCatalog.stages.filter { it.category == selectedCategory }
    }

    WeftScaffold(
        topBar = {
            WeftTopBar(
                title = "GRIP ZERO",
                subtitle = if (offlineMode) "극한 노면 차량 제어 시뮬레이터 · 오프라인" else "극한 노면 차량 제어",
                leading = null,
            )
        },
        bottomBar = {
            WeftSurface(color = colors.surface) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = spacing.lg, vertical = spacing.md),
                    horizontalArrangement = Arrangement.spacedBy(spacing.md),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        WeftText(
                            text = "추천 스테이지 ${recommendedStage.number}",
                            role = WeftTextRole.Caption,
                            color = colors.onSurfaceVariant,
                        )
                        WeftText(
                            text = recommendedStage.titleKo,
                            role = WeftTextRole.Label,
                            maxLines = 1,
                        )
                    }
                    WeftButton(
                        text = "주행 시작",
                        onClick = { onSelectStage(recommendedStage.id) },
                        variant = WeftButtonVariant.Primary,
                    )
                }
            }
        },
    ) { innerPadding ->
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .consumeWindowInsets(innerPadding),
            contentPadding = PaddingValues(
                start = spacing.lg,
                end = spacing.lg,
                top = innerPadding.calculateTopPadding() + spacing.md,
                bottom = innerPadding.calculateBottomPadding() + spacing.xl,
            ),
            verticalArrangement = Arrangement.spacedBy(spacing.md),
        ) {
            item(key = "hero") {
                MasteryHeroCard(
                    totalStars = totalStars,
                    maxStars = maxStars,
                    clearedCount = records.values.count { it.bestStars > 0 },
                    totalStages = StageCatalog.stages.size,
                )
            }

            item(key = "guide") {
                PhysicsGuideCard(
                    expanded = guideExpanded,
                    onToggle = { guideExpanded = !guideExpanded },
                )
            }

            item(key = "filters") {
                LazyRow(
                    horizontalArrangement = Arrangement.spacedBy(spacing.sm),
                ) {
                    items(StageCategory.entries, key = { it.name }) { category ->
                        WeftChip(
                            label = category.labelKo,
                            selected = selectedCategory == category,
                            onClick = { selectedCategory = category },
                        )
                    }
                }
            }

            items(visibleStages, key = { it.id }) { stage ->
                StageCard(
                    stage = stage,
                    record = records[stage.id],
                    onClick = { onSelectStage(stage.id) },
                )
            }
        }
    }
}

@Composable
private fun MasteryHeroCard(
    totalStars: Int,
    maxStars: Int,
    clearedCount: Int,
    totalStages: Int,
) {
    val theme = LocalWeftTheme.current
    val spacing = theme.spacing
    val colors = theme.colors

    val rankTitle = when {
        totalStars >= 16 -> "빙판 마스터 드라이버"
        totalStars >= 10 -> "카운터스티어 전문가"
        totalStars >= 4 -> "극한 탈출 드라이버"
        else -> "트랙션 훈련생"
    }

    WeftCard(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(spacing.lg),
            verticalArrangement = Arrangement.spacedBy(spacing.sm),
        ) {
            WeftText(
                text = rankTitle,
                role = WeftTextRole.Display,
                color = colors.onSurface,
            )
            WeftAnnotatedText(
                text = buildMasterySummaryText(
                    clearedCount = clearedCount,
                    totalStages = totalStages,
                    accentColor = colors.primary,
                ),
                role = WeftTextRole.Body,
                color = colors.onSurfaceVariant,
            )
            WeftDivider(modifier = Modifier.padding(vertical = spacing.xs))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(spacing.xs),
                ) {
                    Image(
                        imageVector = GripZeroIcons.StarFilled,
                        contentDescription = "획득 별 수",
                        modifier = Modifier.size(18.dp),
                        colorFilter = ColorFilter.tint(colors.primary),
                    )
                    WeftText(
                        text = "$totalStars / $maxStars",
                        role = WeftTextRole.Amount,
                        color = colors.onSurface,
                    )
                }
                WeftText(
                    text = "3D 물리 · 전/후/사륜 · AUTO+MANUAL",
                    role = WeftTextRole.Caption,
                    color = colors.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun PhysicsGuideCard(
    expanded: Boolean,
    onToggle: () -> Unit,
) {
    val theme = LocalWeftTheme.current
    val spacing = theme.spacing
    val colors = theme.colors

    WeftCard(
        modifier = Modifier.fillMaxWidth(),
        onClick = onToggle,
    ) {
        Column(
            modifier = Modifier.padding(spacing.lg),
            verticalArrangement = Arrangement.spacedBy(spacing.xs),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                WeftText(
                    text = "극한 노면 물리 탈출 가이드",
                    role = WeftTextRole.Title,
                )
                WeftButton(
                    text = if (expanded) "접기" else "자세히",
                    onClick = onToggle,
                    variant = WeftButtonVariant.Text,
                )
            }
            if (expanded) {
                WeftDivider()
                WeftListItem(
                    headline = "빙판 위 중립(N) 조향 확보",
                    supporting = "평지 블랙아이스에서 급브레이크는 바퀴를 잠그므로, N(중립)으로 구동·제동 저항을 0으로 만들어 횡방향 그립을 되찾습니다.",
                    divider = true,
                )
                WeftListItem(
                    headline = "내리막 수동(M) 저단 엔진브레이크",
                    supporting = "내리막에서는 N이 가속되므로 MANUAL M3→M2 순차 저단 변속으로 바퀴 잠김 없이 안전 감속합니다.",
                    divider = true,
                )
                WeftListItem(
                    headline = "언더스티어 탈출 (전륜 FWD)",
                    supporting = "코너에서 밖으로 밀릴 땐 즉시 악셀을 떼어 앞바퀴로 하중을 옮기고 과도한 조향을 살짝 풀어 그립을 회복하세요.",
                    divider = true,
                )
                WeftListItem(
                    headline = "오버스티어 탈출 (후륜 RWD)",
                    supporting = "차 뒤가 흐르면 미끄러지는 쪽으로 카운터스티어하고 급브레이크는 절대 금물! 악셀을 줄이거나 N으로 자세를 잡으세요.",
                    divider = false,
                )
                Spacer(modifier = Modifier.height(spacing.xs))
                WeftText(
                    text = "데스크탑/웹 키보드: W·↑ 악셀 / S·↓·Space 브레이크 / A·D·←·→ 조향 / Q·E 변속 / N 중립 / M 수동전환 / C 카메라",
                    role = WeftTextRole.Caption,
                    color = colors.onSurfaceVariant,
                )
            } else {
                WeftText(
                    text = "중립(N)·수동 엔진브레이크(M1~M5)·언더/오버스티어 복구 핵심 보기",
                    role = WeftTextRole.Caption,
                    color = colors.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun StageCard(
    stage: StageDefinition,
    record: StageRecord?,
    onClick: () -> Unit,
) {
    val theme = LocalWeftTheme.current
    val spacing = theme.spacing
    val colors = theme.colors
    val shapes = theme.shapes
    val stars = record?.bestStars ?: 0

    WeftCard(
        modifier = Modifier.fillMaxWidth(),
        onClick = onClick,
    ) {
        Column(
            modifier = Modifier.padding(spacing.lg),
            verticalArrangement = Arrangement.spacedBy(spacing.sm),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                WeftSurface(
                    color = colors.surfaceVariant,
                    shape = shapes.small,
                ) {
                    WeftText(
                        text = "STAGE ${stage.number} · ${stage.vehicle.vehicleClass.labelKo} ${stage.vehicle.drivetrain.shortCode}",
                        role = WeftTextRole.Label,
                        color = colors.primary,
                        modifier = Modifier.padding(horizontal = spacing.sm, vertical = spacing.xs),
                    )
                }
                StarRow(stars = stars)
            }

            WeftText(
                text = stage.titleKo,
                role = WeftTextRole.Headline,
                color = colors.onSurface,
            )
            WeftText(
                text = stage.subtitleKo,
                role = WeftTextRole.Body,
                color = colors.onSurfaceVariant,
            )

            WeftDivider()

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                WeftSurface(
                    color = colors.surfaceVariant,
                    shape = shapes.small,
                ) {
                    WeftText(
                        text = stage.hazardTagKo,
                        role = WeftTextRole.Caption,
                        color = colors.onSurfaceVariant,
                        modifier = Modifier.padding(horizontal = spacing.sm, vertical = spacing.xs),
                    )
                }

                val bestTime = record?.bestTimeSec
                WeftText(
                    text = if (bestTime != null) "최고기록 ${formatSeconds(bestTime)}" else "미도전 · ${stage.finishDistanceM.toInt()}m",
                    role = WeftTextRole.Amount,
                    color = if (bestTime != null) colors.success else colors.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun StarRow(stars: Int) {
    val colors = LocalWeftTheme.current.colors
    val spacing = LocalWeftTheme.current.spacing
    Row(
        horizontalArrangement = Arrangement.spacedBy(spacing.xs),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        for (i in 1..3) {
            Image(
                imageVector = GripZeroIcons.StarFilled,
                contentDescription = "별 $i",
                modifier = Modifier.size(16.dp),
                colorFilter = ColorFilter.tint(
                    if (i <= stars) colors.primary else colors.disabledContainer,
                ),
            )
        }
    }
}

private fun buildMasterySummaryText(
    clearedCount: Int,
    totalStages: Int,
    accentColor: androidx.compose.ui.graphics.Color,
): AnnotatedString = buildAnnotatedString {
    append("극한 노면 ")
    withStyle(SpanStyle(color = accentColor, fontWeight = FontWeight.Bold)) {
        append("${clearedCount}/${totalStages}")
    }
    append(" 스테이지를 사고 없이 탈출했습니다.")
}

private fun formatSeconds(sec: Float): String {
    val tenths = (sec * 10f + 0.5f).toInt()
    return "${tenths / 10}.${tenths % 10}s"
}

@Preview
@Composable
private fun StageSelectScreenPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            StageSelectScreen(
                records = mapOf(
                    "stage_1_ice_bridge" to StageRecord("stage_1_ice_bridge", bestStars = 3, bestTimeSec = 13.4f, attempts = 2),
                    "stage_2_ice_descent" to StageRecord("stage_2_ice_descent", bestStars = 2, bestTimeSec = 19.8f, attempts = 3),
                ),
                offlineMode = true,
                onSelectStage = {},
            )
        }
    }
}

@Preview
@Composable
private fun MasteryHeroCardPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            MasteryHeroCard(totalStars = 7, maxStars = 18, clearedCount = 3, totalStages = 6)
        }
    }
}

@Preview
@Composable
private fun PhysicsGuideCardPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            PhysicsGuideCard(expanded = true, onToggle = {})
        }
    }
}

@Preview
@Composable
private fun StageCardPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            StageCard(
                stage = StageCatalog.stages.first(),
                record = StageRecord("stage_1_ice_bridge", bestStars = 3, bestTimeSec = 13.2f, attempts = 1),
                onClick = {},
            )
        }
    }
}

@Preview
@Composable
private fun StarRowPreview() {
    WeftApp(Weft(listOf(MontageDesignSystemWeftContribution()))) {
        WeftThemeProvider(isDarkTheme = true) {
            StarRow(stars = 2)
        }
    }
}
