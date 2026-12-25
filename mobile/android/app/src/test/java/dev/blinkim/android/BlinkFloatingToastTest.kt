package dev.blinkim.android

import dev.blinkim.android.ui.components.ToastTone
import dev.blinkim.android.ui.components.classifyToastTone
import org.junit.Assert.assertEquals
import org.junit.Test

class BlinkFloatingToastTest {
    @Test
    fun classifyToastToneMatchesAllFourLocales() {
        assertEquals(ToastTone.WARNING, classifyToastTone("当前系统剪贴板为空"))
        assertEquals(ToastTone.WARNING, classifyToastTone("System clipboard is empty"))
        assertEquals(ToastTone.WARNING, classifyToastTone("システムクリップボードが空です"))
        assertEquals(ToastTone.WARNING, classifyToastTone("시스템 클립보드가 비어 있습니다"))

        assertEquals(ToastTone.ERROR, classifyToastTone("删除会话失败，请重试"))
        assertEquals(ToastTone.ERROR, classifyToastTone("Pairing failed or expired. Please try again."))
        assertEquals(ToastTone.ERROR, classifyToastTone("ペアリングに失敗しました"))
        assertEquals(ToastTone.ERROR, classifyToastTone("기기를 삭제하지 못했습니다. 실패"))

        assertEquals(ToastTone.SUCCESS, classifyToastTone("已推送当前系统剪贴板"))
        assertEquals(ToastTone.SUCCESS, classifyToastTone("Copied to local clipboard"))
        assertEquals(ToastTone.SUCCESS, classifyToastTone("ローカルクリップボードにコピーしました"))
        assertEquals(ToastTone.SUCCESS, classifyToastTone("대화를 고정했습니다"))

        assertEquals(ToastTone.INFO, classifyToastTone("Syncing keys"))
    }

    @Test
    fun formatBadgeCountCapsAbove99() {
        assertEquals("", formatBadgeCount(0))
        assertEquals("1", formatBadgeCount(1))
        assertEquals("9", formatBadgeCount(9))
        assertEquals("99", formatBadgeCount(99))
        assertEquals("99+", formatBadgeCount(100))
    }
}
