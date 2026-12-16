package dev.blinkim.android.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ChatBubble
import androidx.compose.material.icons.rounded.Devices
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.sp
import androidx.compose.ui.unit.width
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

class CountBadgeAndNavTest {
    @get:Rule val compose = createComposeRule()

    @Test
    fun singleDigitBadgeIsCircularAndMultiDigitExpands() {
        compose.setContent {
            Column {
                CountBadge(
                    count = 1,
                    containerColor = Color.Blue,
                    contentColor = Color.White,
                    size = 18.dp,
                    fontSize = 10.sp,
                    modifier = Modifier.testTag("badge_1"),
                )
                CountBadge(
                    count = 9,
                    containerColor = Color.Blue,
                    contentColor = Color.White,
                    size = 20.dp,
                    fontSize = 11.sp,
                    modifier = Modifier.testTag("badge_9"),
                )
                CountBadge(
                    count = 120,
                    containerColor = Color.Blue,
                    contentColor = Color.White,
                    size = 20.dp,
                    fontSize = 11.sp,
                    modifier = Modifier.testTag("badge_99plus"),
                )
            }
        }
        val b1 = compose.onNodeWithTag("badge_1").getUnclippedBoundsInRoot()
        assertTrue("badge_1=$b1", abs((b1.width - b1.height).value) <= 1f)
        val b9 = compose.onNodeWithTag("badge_9").getUnclippedBoundsInRoot()
        assertTrue("badge_9=$b9", abs((b9.width - b9.height).value) <= 1f)
        val b99 = compose.onNodeWithTag("badge_99plus").getUnclippedBoundsInRoot()
        assertTrue("badge_99plus=$b99", b99.width > b99.height)
    }

    @Test
    fun floatingNavBarSwitchesTabsAndIgnoresCurrentTab() {
        val selected = mutableStateOf("chats")
        var clicks = 0
        compose.setContent {
            FloatingGlassNavBar(
                items = listOf(
                    NavBarItemSpec("chats", "消息", Icons.Rounded.ChatBubble, badgeCount = 3),
                    NavBarItemSpec("devices", "设备", Icons.Rounded.Devices, badgeCount = 1),
                ),
                selectedId = selected.value,
                onSelect = {
                    clicks += 1
                    selected.value = it
                },
            )
        }
        compose.onNodeWithText("消息").performClick()
        compose.runOnIdle { assertEquals(0, clicks) }
        compose.onNodeWithText("设备").performClick()
        compose.runOnIdle {
            assertEquals(1, clicks)
            assertEquals("devices", selected.value)
        }
    }
}
