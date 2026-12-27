package dev.blinkim.android

internal inline fun runSafely(block: () -> Unit) {
    try {
        block()
    } catch (_: Throwable) {
    }
}

internal fun ignoreResult(@Suppress("UNUSED_PARAMETER") value: Any?) = Unit
