// Unified Lucide v1.93.0 UI icons (ISC license).
// Generated from `assets/icons/lucide/*.svg` via `cargo run -p xtask -- gen-icons`.
// Do not edit by hand.

@file:Suppress("unused", "MagicNumber")

package dev.blinkim.android.ui.icons

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

object BlinkIcons {
    private val Ink = SolidColor(Color.Black)

    private inline fun icon(
        name: String,
        autoMirror: Boolean = false,
        block: ImageVector.Builder.() -> Unit,
    ): ImageVector = ImageVector.Builder(
        name = name,
        defaultWidth = 24.dp,
        defaultHeight = 24.dp,
        viewportWidth = 24f,
        viewportHeight = 24f,
        autoMirror = autoMirror,
    ).apply(block).build()

    /** Lucide `arrow-down` */
    val ArrowDown: ImageVector by lazy {
        icon(name = "ArrowDown") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 5.0f)
                lineTo(12.0f, 19.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(19.0f, 12.0f)
                lineTo(12.0f, 19.0f)
                lineTo(5.0f, 12.0f)
            }
        }
    }

    /** Lucide `arrow-left` */
    val ArrowLeft: ImageVector by lazy {
        icon(name = "ArrowLeft", autoMirror = true) {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 19.0f)
                lineTo(5.0f, 12.0f)
                lineTo(12.0f, 5.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(19.0f, 12.0f)
                lineTo(5.0f, 12.0f)
            }
        }
    }

    /** Lucide `arrow-up` */
    val ArrowUp: ImageVector by lazy {
        icon(name = "ArrowUp") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(5.0f, 12.0f)
                lineTo(12.0f, 5.0f)
                lineTo(19.0f, 12.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 19.0f)
                lineTo(12.0f, 5.0f)
            }
        }
    }

    /** Lucide `bell-ring` */
    val BellRing: ImageVector by lazy {
        icon(name = "BellRing") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(10.268f, 21.0f)
                curveTo(10.6253f, 21.6188f, 11.2855f, 21.9999f, 12.0f, 21.9999f)
                curveTo(12.7145f, 21.9999f, 13.3747f, 21.6188f, 13.732f, 21.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(22.0f, 8.0f)
                curveTo(22.0f, 5.7f, 21.2f, 3.7f, 20.0f, 2.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(3.262f, 15.326f)
                curveTo(2.9951f, 15.6185f, 2.926f, 16.041f, 3.0857f, 16.4034f)
                curveTo(3.2455f, 16.7658f, 3.604f, 16.9997f, 4.0f, 17.0f)
                lineTo(20.0f, 17.0f)
                curveTo(20.396f, 17.0001f, 20.7547f, 16.7666f, 20.9149f, 16.4045f)
                curveTo(21.0751f, 16.0424f, 21.0065f, 15.6199f, 20.74f, 15.327f)
                curveTo(19.41f, 13.956f, 18.0f, 12.499f, 18.0f, 8.0f)
                curveTo(18.0f, 4.6863f, 15.3137f, 2.0f, 12.0f, 2.0f)
                curveTo(8.6863f, 2.0f, 6.0f, 4.6863f, 6.0f, 8.0f)
                curveTo(6.0f, 12.499f, 4.589f, 13.956f, 3.262f, 15.326f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4.0f, 2.0f)
                curveTo(2.8f, 3.7f, 2.0f, 5.7f, 2.0f, 8.0f)
            }
        }
    }

    /** Lucide `bookmark` */
    val Bookmark: ImageVector by lazy {
        icon(name = "Bookmark") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(17.0f, 3.0f)
                curveTo(18.1046f, 3.0f, 19.0f, 3.8954f, 19.0f, 5.0f)
                lineTo(19.0f, 20.0f)
                curveTo(18.9999f, 20.3564f, 18.8101f, 20.6858f, 18.5019f, 20.8646f)
                curveTo(18.1936f, 21.0435f, 17.8135f, 21.0448f, 17.504f, 20.868f)
                lineTo(12.992f, 18.29f)
                curveTo(12.3773f, 17.9389f, 11.6227f, 17.9389f, 11.008f, 18.29f)
                lineTo(6.496f, 20.868f)
                curveTo(6.1865f, 21.0448f, 5.8064f, 21.0435f, 5.4981f, 20.8646f)
                curveTo(5.1899f, 20.6858f, 5.0001f, 20.3564f, 5.0f, 20.0f)
                lineTo(5.0f, 5.0f)
                curveTo(5.0f, 3.8954f, 5.8954f, 3.0f, 7.0f, 3.0f)
                close()
            }
        }
    }

    /** Lucide `check` */
    val Check: ImageVector by lazy {
        icon(name = "Check") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(20.0f, 6.0f)
                lineTo(9.0f, 17.0f)
                lineTo(4.0f, 12.0f)
            }
        }
    }

    /** Lucide `check-check` */
    val CheckCheck: ImageVector by lazy {
        icon(name = "CheckCheck") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(18.0f, 6.0f)
                lineTo(7.0f, 17.0f)
                lineTo(2.0f, 12.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(22.0f, 10.0f)
                lineTo(14.5f, 17.5f)
                lineTo(13.0f, 16.0f)
            }
        }
    }

    /** Lucide `circle-alert` */
    val CircleAlert: ImageVector by lazy {
        icon(name = "CircleAlert") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(22.0f, 12.0f)
                curveTo(22.0f, 17.5228f, 17.5228f, 22.0f, 12.0f, 22.0f)
                curveTo(6.4772f, 22.0f, 2.0f, 17.5228f, 2.0f, 12.0f)
                curveTo(2.0f, 6.4772f, 6.4772f, 2.0f, 12.0f, 2.0f)
                curveTo(17.5228f, 2.0f, 22.0f, 6.4772f, 22.0f, 12.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 8.0f)
                lineTo(12.0f, 12.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 16.0f)
                lineTo(12.01f, 16.0f)
            }
        }
    }

    /** Lucide `clipboard` */
    val Clipboard: ImageVector by lazy {
        icon(name = "Clipboard") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(9.0f, 2.0f)
                lineTo(15.0f, 2.0f)
                curveTo(15.5523f, 2.0f, 16.0f, 2.4477f, 16.0f, 3.0f)
                lineTo(16.0f, 5.0f)
                curveTo(16.0f, 5.5523f, 15.5523f, 6.0f, 15.0f, 6.0f)
                lineTo(9.0f, 6.0f)
                curveTo(8.4477f, 6.0f, 8.0f, 5.5523f, 8.0f, 5.0f)
                lineTo(8.0f, 3.0f)
                curveTo(8.0f, 2.4477f, 8.4477f, 2.0f, 9.0f, 2.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 4.0f)
                lineTo(18.0f, 4.0f)
                curveTo(19.1046f, 4.0f, 20.0f, 4.8954f, 20.0f, 6.0f)
                lineTo(20.0f, 20.0f)
                curveTo(20.0f, 21.1046f, 19.1046f, 22.0f, 18.0f, 22.0f)
                lineTo(6.0f, 22.0f)
                curveTo(4.8954f, 22.0f, 4.0f, 21.1046f, 4.0f, 20.0f)
                lineTo(4.0f, 6.0f)
                curveTo(4.0f, 4.8954f, 4.8954f, 4.0f, 6.0f, 4.0f)
                lineTo(8.0f, 4.0f)
            }
        }
    }

    /** Lucide `clipboard-paste` */
    val ClipboardPaste: ImageVector by lazy {
        icon(name = "ClipboardPaste") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 14.0f)
                lineTo(20.0f, 14.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 4.0f)
                lineTo(18.0f, 4.0f)
                curveTo(19.1046f, 4.0f, 20.0f, 4.8954f, 20.0f, 6.0f)
                lineTo(20.0f, 8.37f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(17.0f, 17.0f)
                lineTo(20.0f, 14.0f)
                lineTo(17.0f, 11.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(8.0f, 4.0f)
                lineTo(6.0f, 4.0f)
                curveTo(4.8954f, 4.0f, 4.0f, 4.8954f, 4.0f, 6.0f)
                lineTo(4.0f, 20.0f)
                curveTo(4.0f, 21.1046f, 4.8954f, 22.0f, 6.0f, 22.0f)
                lineTo(18.0f, 22.0f)
                curveTo(19.1046f, 22.0f, 20.0f, 21.1046f, 20.0f, 20.0f)
                lineTo(20.0f, 19.63f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(9.0f, 2.0f)
                lineTo(15.0f, 2.0f)
                curveTo(15.5523f, 2.0f, 16.0f, 2.4477f, 16.0f, 3.0f)
                lineTo(16.0f, 5.0f)
                curveTo(16.0f, 5.5523f, 15.5523f, 6.0f, 15.0f, 6.0f)
                lineTo(9.0f, 6.0f)
                curveTo(8.4477f, 6.0f, 8.0f, 5.5523f, 8.0f, 5.0f)
                lineTo(8.0f, 3.0f)
                curveTo(8.0f, 2.4477f, 8.4477f, 2.0f, 9.0f, 2.0f)
                close()
            }
        }
    }

    /** Lucide `clock` */
    val Clock: ImageVector by lazy {
        icon(name = "Clock") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(22.0f, 12.0f)
                curveTo(22.0f, 17.5228f, 17.5228f, 22.0f, 12.0f, 22.0f)
                curveTo(6.4772f, 22.0f, 2.0f, 17.5228f, 2.0f, 12.0f)
                curveTo(2.0f, 6.4772f, 6.4772f, 2.0f, 12.0f, 2.0f)
                curveTo(17.5228f, 2.0f, 22.0f, 6.4772f, 22.0f, 12.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 6.0f)
                lineTo(12.0f, 12.0f)
                lineTo(16.0f, 14.0f)
            }
        }
    }

    /** Lucide `code` */
    val Code: ImageVector by lazy {
        icon(name = "Code") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 18.0f)
                lineTo(22.0f, 12.0f)
                lineTo(16.0f, 6.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(8.0f, 6.0f)
                lineTo(2.0f, 12.0f)
                lineTo(8.0f, 18.0f)
            }
        }
    }

    /** Lucide `copy` */
    val Copy: ImageVector by lazy {
        icon(name = "Copy") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(10.0f, 8.0f)
                lineTo(20.0f, 8.0f)
                curveTo(21.1046f, 8.0f, 22.0f, 8.8954f, 22.0f, 10.0f)
                lineTo(22.0f, 20.0f)
                curveTo(22.0f, 21.1046f, 21.1046f, 22.0f, 20.0f, 22.0f)
                lineTo(10.0f, 22.0f)
                curveTo(8.8954f, 22.0f, 8.0f, 21.1046f, 8.0f, 20.0f)
                lineTo(8.0f, 10.0f)
                curveTo(8.0f, 8.8954f, 8.8954f, 8.0f, 10.0f, 8.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4.0f, 16.0f)
                curveTo(2.9f, 16.0f, 2.0f, 15.1f, 2.0f, 14.0f)
                lineTo(2.0f, 4.0f)
                curveTo(2.0f, 2.9f, 2.9f, 2.0f, 4.0f, 2.0f)
                lineTo(14.0f, 2.0f)
                curveTo(15.1f, 2.0f, 16.0f, 2.9f, 16.0f, 4.0f)
            }
        }
    }

    /** Lucide `download` */
    val Download: ImageVector by lazy {
        icon(name = "Download") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 15.0f)
                lineTo(12.0f, 3.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(21.0f, 15.0f)
                lineTo(21.0f, 19.0f)
                curveTo(21.0f, 20.1046f, 20.1046f, 21.0f, 19.0f, 21.0f)
                lineTo(5.0f, 21.0f)
                curveTo(3.8954f, 21.0f, 3.0f, 20.1046f, 3.0f, 19.0f)
                lineTo(3.0f, 15.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(7.0f, 10.0f)
                lineTo(12.0f, 15.0f)
                lineTo(17.0f, 10.0f)
            }
        }
    }

    /** Lucide `ellipsis` */
    val Ellipsis: ImageVector by lazy {
        icon(name = "Ellipsis") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(13.0f, 12.0f)
                curveTo(13.0f, 12.5523f, 12.5523f, 13.0f, 12.0f, 13.0f)
                curveTo(11.4477f, 13.0f, 11.0f, 12.5523f, 11.0f, 12.0f)
                curveTo(11.0f, 11.4477f, 11.4477f, 11.0f, 12.0f, 11.0f)
                curveTo(12.5523f, 11.0f, 13.0f, 11.4477f, 13.0f, 12.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(20.0f, 12.0f)
                curveTo(20.0f, 12.5523f, 19.5523f, 13.0f, 19.0f, 13.0f)
                curveTo(18.4477f, 13.0f, 18.0f, 12.5523f, 18.0f, 12.0f)
                curveTo(18.0f, 11.4477f, 18.4477f, 11.0f, 19.0f, 11.0f)
                curveTo(19.5523f, 11.0f, 20.0f, 11.4477f, 20.0f, 12.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(6.0f, 12.0f)
                curveTo(6.0f, 12.5523f, 5.5523f, 13.0f, 5.0f, 13.0f)
                curveTo(4.4477f, 13.0f, 4.0f, 12.5523f, 4.0f, 12.0f)
                curveTo(4.0f, 11.4477f, 4.4477f, 11.0f, 5.0f, 11.0f)
                curveTo(5.5523f, 11.0f, 6.0f, 11.4477f, 6.0f, 12.0f)
                close()
            }
        }
    }

    /** Lucide `eye` */
    val Eye: ImageVector by lazy {
        icon(name = "Eye") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(2.062f, 12.348f)
                curveTo(1.9787f, 12.1235f, 1.9787f, 11.8765f, 2.062f, 11.652f)
                curveTo(3.722f, 7.6269f, 7.646f, 5.0006f, 12.0f, 5.0006f)
                curveTo(16.354f, 5.0006f, 20.278f, 7.6269f, 21.938f, 11.652f)
                curveTo(22.0213f, 11.8765f, 22.0213f, 12.1235f, 21.938f, 12.348f)
                curveTo(20.278f, 16.3731f, 16.354f, 18.9994f, 12.0f, 18.9994f)
                curveTo(7.646f, 18.9994f, 3.722f, 16.3731f, 2.062f, 12.348f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(15.0f, 12.0f)
                curveTo(15.0f, 13.6569f, 13.6569f, 15.0f, 12.0f, 15.0f)
                curveTo(10.3431f, 15.0f, 9.0f, 13.6569f, 9.0f, 12.0f)
                curveTo(9.0f, 10.3431f, 10.3431f, 9.0f, 12.0f, 9.0f)
                curveTo(13.6569f, 9.0f, 15.0f, 10.3431f, 15.0f, 12.0f)
                close()
            }
        }
    }

    /** Lucide `eye-off` */
    val EyeOff: ImageVector by lazy {
        icon(name = "EyeOff") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(10.733f, 5.076f)
                curveTo(15.5201f, 4.5055f, 20.1012f, 7.1936f, 21.938f, 11.651f)
                curveTo(22.0213f, 11.8755f, 22.0213f, 12.1225f, 21.938f, 12.347f)
                curveTo(21.5705f, 13.238f, 21.0848f, 14.0755f, 20.494f, 14.837f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(14.084f, 14.158f)
                curveTo(12.9069f, 15.2949f, 11.0357f, 15.2787f, 9.8785f, 14.1215f)
                curveTo(8.7213f, 12.9643f, 8.7051f, 11.0931f, 9.842f, 9.916f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(17.479f, 17.499f)
                curveTo(14.7949f, 19.0889f, 11.5525f, 19.4345f, 8.5936f, 18.4459f)
                curveTo(5.6348f, 17.4573f, 3.2513f, 15.2321f, 2.062f, 12.348f)
                curveTo(1.9787f, 12.1235f, 1.9787f, 11.8765f, 2.062f, 11.652f)
                curveTo(2.9486f, 9.5019f, 4.5087f, 7.6972f, 6.508f, 6.509f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(2.0f, 2.0f)
                lineTo(22.0f, 22.0f)
            }
        }
    }

    /** Lucide `file` */
    val File: ImageVector by lazy {
        icon(name = "File") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(6.0f, 22.0f)
                curveTo(4.8954f, 22.0f, 4.0f, 21.1046f, 4.0f, 20.0f)
                lineTo(4.0f, 4.0f)
                curveTo(4.0f, 2.8954f, 4.8954f, 2.0f, 6.0f, 2.0f)
                lineTo(14.0f, 2.0f)
                curveTo(14.6394f, 1.999f, 15.2527f, 2.2531f, 15.704f, 2.706f)
                lineTo(19.292f, 6.294f)
                curveTo(19.7461f, 6.7454f, 20.001f, 7.3597f, 20.0f, 8.0f)
                lineTo(20.0f, 20.0f)
                curveTo(20.0f, 21.1046f, 19.1046f, 22.0f, 18.0f, 22.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(14.0f, 2.0f)
                lineTo(14.0f, 7.0f)
                curveTo(14.0f, 7.5523f, 14.4477f, 8.0f, 15.0f, 8.0f)
                lineTo(20.0f, 8.0f)
            }
        }
    }

    /** Lucide `file-archive` */
    val FileArchive: ImageVector by lazy {
        icon(name = "FileArchive") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(13.659f, 22.0f)
                lineTo(18.0f, 22.0f)
                curveTo(19.1046f, 22.0f, 20.0f, 21.1046f, 20.0f, 20.0f)
                lineTo(20.0f, 8.0f)
                curveTo(20.0016f, 7.3599f, 19.7474f, 6.7458f, 19.294f, 6.294f)
                lineTo(15.706f, 2.706f)
                curveTo(15.2542f, 2.2526f, 14.6401f, 1.9984f, 14.0f, 2.0f)
                lineTo(6.0f, 2.0f)
                curveTo(4.8954f, 2.0f, 4.0f, 2.8954f, 4.0f, 4.0f)
                lineTo(4.0f, 15.5f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(14.0f, 2.0f)
                lineTo(14.0f, 7.0f)
                curveTo(14.0f, 7.5523f, 14.4477f, 8.0f, 15.0f, 8.0f)
                lineTo(20.0f, 8.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(8.0f, 12.0f)
                lineTo(8.0f, 11.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(8.0f, 18.0f)
                lineTo(8.0f, 16.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(8.0f, 7.0f)
                lineTo(8.0f, 6.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(10.0f, 20.0f)
                curveTo(10.0f, 21.1046f, 9.1046f, 22.0f, 8.0f, 22.0f)
                curveTo(6.8954f, 22.0f, 6.0f, 21.1046f, 6.0f, 20.0f)
                curveTo(6.0f, 18.8954f, 6.8954f, 18.0f, 8.0f, 18.0f)
                curveTo(9.1046f, 18.0f, 10.0f, 18.8954f, 10.0f, 20.0f)
                close()
            }
        }
    }

    /** Lucide `file-code` */
    val FileCode: ImageVector by lazy {
        icon(name = "FileCode") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(6.0f, 22.0f)
                curveTo(4.8954f, 22.0f, 4.0f, 21.1046f, 4.0f, 20.0f)
                lineTo(4.0f, 4.0f)
                curveTo(4.0f, 2.8954f, 4.8954f, 2.0f, 6.0f, 2.0f)
                lineTo(14.0f, 2.0f)
                curveTo(14.6394f, 1.999f, 15.2527f, 2.2531f, 15.704f, 2.706f)
                lineTo(19.292f, 6.294f)
                curveTo(19.7461f, 6.7454f, 20.001f, 7.3597f, 20.0f, 8.0f)
                lineTo(20.0f, 20.0f)
                curveTo(20.0f, 21.1046f, 19.1046f, 22.0f, 18.0f, 22.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(14.0f, 2.0f)
                lineTo(14.0f, 7.0f)
                curveTo(14.0f, 7.5523f, 14.4477f, 8.0f, 15.0f, 8.0f)
                lineTo(20.0f, 8.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(10.0f, 12.5f)
                lineTo(8.0f, 15.0f)
                lineTo(10.0f, 17.5f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(14.0f, 12.5f)
                lineTo(16.0f, 15.0f)
                lineTo(14.0f, 17.5f)
            }
        }
    }

    /** Lucide `file-text` */
    val FileText: ImageVector by lazy {
        icon(name = "FileText") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(6.0f, 22.0f)
                curveTo(4.8954f, 22.0f, 4.0f, 21.1046f, 4.0f, 20.0f)
                lineTo(4.0f, 4.0f)
                curveTo(4.0f, 2.8954f, 4.8954f, 2.0f, 6.0f, 2.0f)
                lineTo(14.0f, 2.0f)
                curveTo(14.6394f, 1.999f, 15.2527f, 2.2531f, 15.704f, 2.706f)
                lineTo(19.292f, 6.294f)
                curveTo(19.7461f, 6.7454f, 20.001f, 7.3597f, 20.0f, 8.0f)
                lineTo(20.0f, 20.0f)
                curveTo(20.0f, 21.1046f, 19.1046f, 22.0f, 18.0f, 22.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(14.0f, 2.0f)
                lineTo(14.0f, 7.0f)
                curveTo(14.0f, 7.5523f, 14.4477f, 8.0f, 15.0f, 8.0f)
                lineTo(20.0f, 8.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(10.0f, 9.0f)
                lineTo(8.0f, 9.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 13.0f)
                lineTo(8.0f, 13.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 17.0f)
                lineTo(8.0f, 17.0f)
            }
        }
    }

    /** Lucide `flashlight` */
    val Flashlight: ImageVector by lazy {
        icon(name = "Flashlight") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(18.0f, 6.0f)
                curveTo(18.0f, 8.0f, 16.0f, 8.0f, 16.0f, 10.0f)
                lineTo(16.0f, 20.0f)
                curveTo(16.0f, 21.1046f, 15.1046f, 22.0f, 14.0f, 22.0f)
                lineTo(10.0f, 22.0f)
                curveTo(8.8954f, 22.0f, 8.0f, 21.1046f, 8.0f, 20.0f)
                lineTo(8.0f, 10.0f)
                curveTo(8.0f, 8.0f, 6.0f, 8.0f, 6.0f, 6.0f)
                lineTo(6.0f, 2.0f)
                lineTo(18.0f, 2.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(6.0f, 6.0f)
                lineTo(18.0f, 6.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 12.0f)
                lineTo(12.0f, 12.0f)
            }
        }
    }

    /** Lucide `flashlight-off` */
    val FlashlightOff: ImageVector by lazy {
        icon(name = "FlashlightOff") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 16.0f)
                lineTo(16.0f, 20.0f)
                curveTo(16.0f, 21.1046f, 15.1046f, 22.0f, 14.0f, 22.0f)
                lineTo(10.0f, 22.0f)
                curveTo(8.8954f, 22.0f, 8.0f, 21.1046f, 8.0f, 20.0f)
                lineTo(8.0f, 10.0f)
                curveTo(8.0f, 8.0f, 6.0f, 8.0f, 6.0f, 6.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(7.0f, 2.0f)
                lineTo(18.0f, 2.0f)
                lineTo(18.0f, 6.0f)
                curveTo(18.0f, 8.0f, 16.0f, 8.0f, 16.0f, 10.0f)
                lineTo(16.0f, 11.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(11.0f, 6.0f)
                lineTo(18.0f, 6.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(2.0f, 2.0f)
                lineTo(22.0f, 22.0f)
            }
        }
    }

    /** Lucide `folder` */
    val Folder: ImageVector by lazy {
        icon(name = "Folder") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(20.0f, 20.0f)
                curveTo(21.1046f, 20.0f, 22.0f, 19.1046f, 22.0f, 18.0f)
                lineTo(22.0f, 8.0f)
                curveTo(22.0f, 6.8954f, 21.1046f, 6.0f, 20.0f, 6.0f)
                lineTo(12.1f, 6.0f)
                curveTo(11.4203f, 6.0067f, 10.7838f, 5.6677f, 10.41f, 5.1f)
                lineTo(9.6f, 3.9f)
                curveTo(9.2301f, 3.3383f, 8.6026f, 3.0001f, 7.93f, 3.0f)
                lineTo(4.0f, 3.0f)
                curveTo(2.8954f, 3.0f, 2.0f, 3.8954f, 2.0f, 5.0f)
                lineTo(2.0f, 18.0f)
                curveTo(2.0f, 19.1046f, 2.8954f, 20.0f, 4.0f, 20.0f)
                close()
            }
        }
    }

    /** Lucide `folder-open` */
    val FolderOpen: ImageVector by lazy {
        icon(name = "FolderOpen") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(6.0f, 14.0f)
                lineTo(7.5f, 11.1f)
                curveTo(7.8323f, 10.4401f, 8.5013f, 10.0171f, 9.24f, 10.0f)
                lineTo(20.0f, 10.0f)
                curveTo(20.6192f, 9.9989f, 21.204f, 10.2847f, 21.5836f, 10.7739f)
                curveTo(21.9632f, 11.263f, 22.0948f, 11.9005f, 21.94f, 12.5f)
                lineTo(20.4f, 18.5f)
                curveTo(20.1708f, 19.3879f, 19.367f, 20.0062f, 18.45f, 20.0f)
                lineTo(4.0f, 20.0f)
                curveTo(2.8954f, 20.0f, 2.0f, 19.1046f, 2.0f, 18.0f)
                lineTo(2.0f, 5.0f)
                curveTo(2.0f, 3.8954f, 2.8954f, 3.0f, 4.0f, 3.0f)
                lineTo(7.9f, 3.0f)
                curveTo(8.5797f, 2.9933f, 9.2162f, 3.3323f, 9.59f, 3.9f)
                lineTo(10.4f, 5.1f)
                curveTo(10.7699f, 5.6617f, 11.3974f, 5.9999f, 12.07f, 6.0f)
                lineTo(18.0f, 6.0f)
                curveTo(19.1046f, 6.0f, 20.0f, 6.8954f, 20.0f, 8.0f)
                lineTo(20.0f, 10.0f)
            }
        }
    }

    /** Lucide `forward` */
    val Forward: ImageVector by lazy {
        icon(name = "Forward", autoMirror = true) {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(15.0f, 17.0f)
                lineTo(20.0f, 12.0f)
                lineTo(15.0f, 7.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4.0f, 18.0f)
                lineTo(4.0f, 16.0f)
                curveTo(4.0f, 13.7909f, 5.7909f, 12.0f, 8.0f, 12.0f)
                lineTo(20.0f, 12.0f)
            }
        }
    }

    /** Lucide `globe` */
    val Globe: ImageVector by lazy {
        icon(name = "Globe") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(22.0f, 12.0f)
                curveTo(22.0f, 17.5228f, 17.5228f, 22.0f, 12.0f, 22.0f)
                curveTo(6.4772f, 22.0f, 2.0f, 17.5228f, 2.0f, 12.0f)
                curveTo(2.0f, 6.4772f, 6.4772f, 2.0f, 12.0f, 2.0f)
                curveTo(17.5228f, 2.0f, 22.0f, 6.4772f, 22.0f, 12.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 2.0f)
                curveTo(6.6667f, 7.6f, 6.6667f, 16.4f, 12.0f, 22.0f)
                curveTo(17.3333f, 16.4f, 17.3333f, 7.6f, 12.0f, 2.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(2.0f, 12.0f)
                lineTo(22.0f, 12.0f)
            }
        }
    }

    /** Lucide `heart` */
    val Heart: ImageVector by lazy {
        icon(name = "Heart") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(2.0f, 9.5f)
                curveTo(2.0f, 7.2219f, 3.4044f, 5.1797f, 5.5316f, 4.3644f)
                curveTo(7.6588f, 3.5491f, 10.0684f, 4.1295f, 11.591f, 5.824f)
                curveTo(11.6969f, 5.9372f, 11.845f, 6.0015f, 12.0f, 6.0015f)
                curveTo(12.155f, 6.0015f, 12.3031f, 5.9372f, 12.409f, 5.824f)
                curveTo(13.9271f, 4.1182f, 16.3426f, 3.5302f, 18.4749f, 4.3475f)
                curveTo(20.6071f, 5.1647f, 22.0109f, 7.2165f, 22.0f, 9.5f)
                curveTo(22.0f, 11.79f, 20.5f, 13.5f, 19.0f, 15.0f)
                lineTo(13.508f, 20.313f)
                curveTo(13.1311f, 20.7459f, 12.5863f, 20.996f, 12.0123f, 20.9996f)
                curveTo(11.4383f, 21.0033f, 10.8904f, 20.7601f, 10.508f, 20.332f)
                lineTo(5.0f, 15.0f)
                curveTo(3.5f, 13.5f, 2.0f, 11.8f, 2.0f, 9.5f)
            }
        }
    }

    /** Lucide `image` */
    val Image: ImageVector by lazy {
        icon(name = "Image") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(5.0f, 3.0f)
                lineTo(19.0f, 3.0f)
                curveTo(20.1046f, 3.0f, 21.0f, 3.8954f, 21.0f, 5.0f)
                lineTo(21.0f, 19.0f)
                curveTo(21.0f, 20.1046f, 20.1046f, 21.0f, 19.0f, 21.0f)
                lineTo(5.0f, 21.0f)
                curveTo(3.8954f, 21.0f, 3.0f, 20.1046f, 3.0f, 19.0f)
                lineTo(3.0f, 5.0f)
                curveTo(3.0f, 3.8954f, 3.8954f, 3.0f, 5.0f, 3.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(11.0f, 9.0f)
                curveTo(11.0f, 10.1046f, 10.1046f, 11.0f, 9.0f, 11.0f)
                curveTo(7.8954f, 11.0f, 7.0f, 10.1046f, 7.0f, 9.0f)
                curveTo(7.0f, 7.8954f, 7.8954f, 7.0f, 9.0f, 7.0f)
                curveTo(10.1046f, 7.0f, 11.0f, 7.8954f, 11.0f, 9.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(21.0f, 15.0f)
                lineTo(17.914f, 11.914f)
                curveTo(17.133f, 11.1332f, 15.867f, 11.1332f, 15.086f, 11.914f)
                lineTo(6.0f, 21.0f)
            }
        }
    }

    /** Lucide `key-round` */
    val KeyRound: ImageVector by lazy {
        icon(name = "KeyRound") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(2.586f, 17.414f)
                curveTo(2.2109f, 17.789f, 2.0001f, 18.2976f, 2.0f, 18.828f)
                lineTo(2.0f, 21.0f)
                curveTo(2.0f, 21.5523f, 2.4477f, 22.0f, 3.0f, 22.0f)
                lineTo(6.0f, 22.0f)
                curveTo(6.5523f, 22.0f, 7.0f, 21.5523f, 7.0f, 21.0f)
                lineTo(7.0f, 20.0f)
                curveTo(7.0f, 19.4477f, 7.4477f, 19.0f, 8.0f, 19.0f)
                lineTo(9.0f, 19.0f)
                curveTo(9.5523f, 19.0f, 10.0f, 18.5523f, 10.0f, 18.0f)
                lineTo(10.0f, 17.0f)
                curveTo(10.0f, 16.4477f, 10.4477f, 16.0f, 11.0f, 16.0f)
                lineTo(11.172f, 16.0f)
                curveTo(11.7024f, 15.9999f, 12.211f, 15.7891f, 12.586f, 15.414f)
                lineTo(13.4f, 14.6f)
                curveTo(16.2622f, 15.597f, 19.4336f, 14.4836f, 21.0444f, 11.9161f)
                curveTo(22.6551f, 9.3487f, 22.2776f, 6.0087f, 20.1344f, 3.8656f)
                curveTo(17.9913f, 1.7224f, 14.6513f, 1.3449f, 12.0839f, 2.9556f)
                curveTo(9.5164f, 4.5664f, 8.403f, 7.7378f, 9.4f, 10.6f)
                close()
            }
            path(fill = Ink, stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(17.0f, 7.5f)
                curveTo(17.0f, 7.7761f, 16.7761f, 8.0f, 16.5f, 8.0f)
                curveTo(16.2239f, 8.0f, 16.0f, 7.7761f, 16.0f, 7.5f)
                curveTo(16.0f, 7.2239f, 16.2239f, 7.0f, 16.5f, 7.0f)
                curveTo(16.7761f, 7.0f, 17.0f, 7.2239f, 17.0f, 7.5f)
                close()
            }
        }
    }

    /** Lucide `laptop` */
    val Laptop: ImageVector by lazy {
        icon(name = "Laptop") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(18.0f, 5.0f)
                curveTo(19.1046f, 5.0f, 20.0f, 5.8954f, 20.0f, 7.0f)
                lineTo(20.0f, 15.526f)
                curveTo(19.9999f, 15.8374f, 20.0725f, 16.1446f, 20.212f, 16.423f)
                lineTo(21.28f, 18.55f)
                curveTo(21.4368f, 18.8611f, 21.4203f, 19.2314f, 21.2366f, 19.5274f)
                curveTo(21.0529f, 19.8234f, 20.7284f, 20.0024f, 20.38f, 20.0f)
                lineTo(3.62f, 20.0f)
                curveTo(3.2716f, 20.0024f, 2.9471f, 19.8234f, 2.7634f, 19.5274f)
                curveTo(2.5797f, 19.2314f, 2.5632f, 18.8611f, 2.72f, 18.55f)
                lineTo(3.788f, 16.423f)
                curveTo(3.9275f, 16.1446f, 4.0001f, 15.8374f, 4.0f, 15.526f)
                lineTo(4.0f, 7.0f)
                curveTo(4.0f, 5.8954f, 4.8954f, 5.0f, 6.0f, 5.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(20.054f, 15.987f)
                lineTo(3.946f, 15.987f)
            }
        }
    }

    /** Lucide `layout-grid` */
    val LayoutGrid: ImageVector by lazy {
        icon(name = "LayoutGrid") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4.0f, 3.0f)
                lineTo(9.0f, 3.0f)
                curveTo(9.5523f, 3.0f, 10.0f, 3.4477f, 10.0f, 4.0f)
                lineTo(10.0f, 9.0f)
                curveTo(10.0f, 9.5523f, 9.5523f, 10.0f, 9.0f, 10.0f)
                lineTo(4.0f, 10.0f)
                curveTo(3.4477f, 10.0f, 3.0f, 9.5523f, 3.0f, 9.0f)
                lineTo(3.0f, 4.0f)
                curveTo(3.0f, 3.4477f, 3.4477f, 3.0f, 4.0f, 3.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(15.0f, 3.0f)
                lineTo(20.0f, 3.0f)
                curveTo(20.5523f, 3.0f, 21.0f, 3.4477f, 21.0f, 4.0f)
                lineTo(21.0f, 9.0f)
                curveTo(21.0f, 9.5523f, 20.5523f, 10.0f, 20.0f, 10.0f)
                lineTo(15.0f, 10.0f)
                curveTo(14.4477f, 10.0f, 14.0f, 9.5523f, 14.0f, 9.0f)
                lineTo(14.0f, 4.0f)
                curveTo(14.0f, 3.4477f, 14.4477f, 3.0f, 15.0f, 3.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(15.0f, 14.0f)
                lineTo(20.0f, 14.0f)
                curveTo(20.5523f, 14.0f, 21.0f, 14.4477f, 21.0f, 15.0f)
                lineTo(21.0f, 20.0f)
                curveTo(21.0f, 20.5523f, 20.5523f, 21.0f, 20.0f, 21.0f)
                lineTo(15.0f, 21.0f)
                curveTo(14.4477f, 21.0f, 14.0f, 20.5523f, 14.0f, 20.0f)
                lineTo(14.0f, 15.0f)
                curveTo(14.0f, 14.4477f, 14.4477f, 14.0f, 15.0f, 14.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4.0f, 14.0f)
                lineTo(9.0f, 14.0f)
                curveTo(9.5523f, 14.0f, 10.0f, 14.4477f, 10.0f, 15.0f)
                lineTo(10.0f, 20.0f)
                curveTo(10.0f, 20.5523f, 9.5523f, 21.0f, 9.0f, 21.0f)
                lineTo(4.0f, 21.0f)
                curveTo(3.4477f, 21.0f, 3.0f, 20.5523f, 3.0f, 20.0f)
                lineTo(3.0f, 15.0f)
                curveTo(3.0f, 14.4477f, 3.4477f, 14.0f, 4.0f, 14.0f)
                close()
            }
        }
    }

    /** Lucide `link` */
    val Link: ImageVector by lazy {
        icon(name = "Link") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(11.0f, 6.0f)
                lineTo(12.5f, 4.5f)
                curveTo(13.9359f, 3.1558f, 16.0265f, 2.7784f, 17.8418f, 3.5356f)
                curveTo(19.6571f, 4.2928f, 20.8598f, 6.0439f, 20.915f, 8.01f)
                curveTo(20.9162f, 9.3133f, 20.4085f, 10.5655f, 19.5f, 11.5f)
                lineTo(18.0f, 13.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(13.0f, 18.0f)
                lineTo(11.5f, 19.5f)
                curveTo(10.0641f, 20.8442f, 7.9735f, 21.2216f, 6.1582f, 20.4644f)
                curveTo(4.3429f, 19.7072f, 3.1402f, 17.9561f, 3.085f, 15.99f)
                curveTo(3.0838f, 14.6867f, 3.5915f, 13.4345f, 4.5f, 12.5f)
                lineTo(6.0f, 11.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(9.0f, 15.0f)
                lineTo(15.0f, 9.0f)
            }
        }
    }

    /** Lucide `loader-circle` */
    val LoaderCircle: ImageVector by lazy {
        icon(name = "LoaderCircle") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(21.0f, 12.0f)
                curveTo(20.9998f, 15.899f, 18.4891f, 19.3544f, 14.7809f, 20.5592f)
                curveTo(11.0727f, 21.7639f, 7.0105f, 20.4439f, 4.7188f, 17.2895f)
                curveTo(2.4271f, 14.1351f, 2.4271f, 9.8638f, 4.7188f, 6.7095f)
                curveTo(7.0106f, 3.5552f, 11.0728f, 2.2352f, 14.781f, 3.44f)
            }
        }
    }

    /** Lucide `lock` */
    val Lock: ImageVector by lazy {
        icon(name = "Lock") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(5.0f, 11.0f)
                lineTo(19.0f, 11.0f)
                curveTo(20.1046f, 11.0f, 21.0f, 11.8954f, 21.0f, 13.0f)
                lineTo(21.0f, 20.0f)
                curveTo(21.0f, 21.1046f, 20.1046f, 22.0f, 19.0f, 22.0f)
                lineTo(5.0f, 22.0f)
                curveTo(3.8954f, 22.0f, 3.0f, 21.1046f, 3.0f, 20.0f)
                lineTo(3.0f, 13.0f)
                curveTo(3.0f, 11.8954f, 3.8954f, 11.0f, 5.0f, 11.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(7.0f, 11.0f)
                lineTo(7.0f, 7.0f)
                curveTo(7.0f, 4.2386f, 9.2386f, 2.0f, 12.0f, 2.0f)
                curveTo(14.7614f, 2.0f, 17.0f, 4.2386f, 17.0f, 7.0f)
                lineTo(17.0f, 11.0f)
            }
        }
    }

    /** Lucide `message-square` */
    val MessageSquare: ImageVector by lazy {
        icon(name = "MessageSquare", autoMirror = true) {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(22.0f, 17.0f)
                curveTo(22.0f, 18.1046f, 21.1046f, 19.0f, 20.0f, 19.0f)
                lineTo(6.828f, 19.0f)
                curveTo(6.2976f, 19.0001f, 5.789f, 19.2109f, 5.414f, 19.586f)
                lineTo(3.212f, 21.788f)
                curveTo(3.0089f, 21.991f, 2.7036f, 22.0517f, 2.4383f, 21.9419f)
                curveTo(2.173f, 21.832f, 2.0f, 21.5731f, 2.0f, 21.286f)
                lineTo(2.0f, 5.0f)
                curveTo(2.0f, 3.8954f, 2.8954f, 3.0f, 4.0f, 3.0f)
                lineTo(20.0f, 3.0f)
                curveTo(21.1046f, 3.0f, 22.0f, 3.8954f, 22.0f, 5.0f)
                close()
            }
        }
    }

    /** Lucide `minus` */
    val Minus: ImageVector by lazy {
        icon(name = "Minus") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(5.0f, 12.0f)
                lineTo(19.0f, 12.0f)
            }
        }
    }

    /** Lucide `monitor` */
    val Monitor: ImageVector by lazy {
        icon(name = "Monitor") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4.0f, 3.0f)
                lineTo(20.0f, 3.0f)
                curveTo(21.1046f, 3.0f, 22.0f, 3.8954f, 22.0f, 5.0f)
                lineTo(22.0f, 15.0f)
                curveTo(22.0f, 16.1046f, 21.1046f, 17.0f, 20.0f, 17.0f)
                lineTo(4.0f, 17.0f)
                curveTo(2.8954f, 17.0f, 2.0f, 16.1046f, 2.0f, 15.0f)
                lineTo(2.0f, 5.0f)
                curveTo(2.0f, 3.8954f, 2.8954f, 3.0f, 4.0f, 3.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(8.0f, 21.0f)
                lineTo(16.0f, 21.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 17.0f)
                lineTo(12.0f, 21.0f)
            }
        }
    }

    /** Lucide `monitor-smartphone` */
    val MonitorSmartphone: ImageVector by lazy {
        icon(name = "MonitorSmartphone") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(10.0f, 14.0f)
                lineTo(10.0f, 18.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(18.0f, 5.0f)
                curveTo(18.0f, 3.8954f, 17.1046f, 3.0f, 16.0f, 3.0f)
                lineTo(4.0f, 3.0f)
                curveTo(2.8954f, 3.0f, 2.0f, 3.8954f, 2.0f, 5.0f)
                lineTo(2.0f, 12.0f)
                curveTo(2.0f, 13.1046f, 2.8954f, 14.0f, 4.0f, 14.0f)
                lineTo(11.0f, 14.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(7.0f, 18.0f)
                lineTo(11.0f, 18.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(17.0f, 9.0f)
                lineTo(20.0f, 9.0f)
                curveTo(21.1046f, 9.0f, 22.0f, 9.8954f, 22.0f, 11.0f)
                lineTo(22.0f, 19.0f)
                curveTo(22.0f, 20.1046f, 21.1046f, 21.0f, 20.0f, 21.0f)
                lineTo(17.0f, 21.0f)
                curveTo(15.8954f, 21.0f, 15.0f, 20.1046f, 15.0f, 19.0f)
                lineTo(15.0f, 11.0f)
                curveTo(15.0f, 9.8954f, 15.8954f, 9.0f, 17.0f, 9.0f)
                close()
            }
        }
    }

    /** Lucide `moon` */
    val Moon: ImageVector by lazy {
        icon(name = "Moon") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(20.985f, 12.486f)
                curveTo(20.7239f, 17.3235f, 16.6804f, 21.0863f, 11.8366f, 20.9994f)
                curveTo(6.9929f, 20.9125f, 3.087f, 17.007f, 2.9996f, 12.1633f)
                curveTo(2.9121f, 7.3195f, 6.6745f, 3.2757f, 11.512f, 3.014f)
                curveTo(11.917f, 2.992f, 12.129f, 3.474f, 11.914f, 3.817f)
                curveTo(10.4332f, 6.1863f, 10.7837f, 9.2641f, 12.7593f, 11.2397f)
                curveTo(14.7349f, 13.2153f, 17.8127f, 13.5658f, 20.182f, 12.085f)
                curveTo(20.526f, 11.87f, 21.007f, 12.081f, 20.985f, 12.486f)
            }
        }
    }

    /** Lucide `panel-right` */
    val PanelRight: ImageVector by lazy {
        icon(name = "PanelRight") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(5.0f, 3.0f)
                lineTo(19.0f, 3.0f)
                curveTo(20.1046f, 3.0f, 21.0f, 3.8954f, 21.0f, 5.0f)
                lineTo(21.0f, 19.0f)
                curveTo(21.0f, 20.1046f, 20.1046f, 21.0f, 19.0f, 21.0f)
                lineTo(5.0f, 21.0f)
                curveTo(3.8954f, 21.0f, 3.0f, 20.1046f, 3.0f, 19.0f)
                lineTo(3.0f, 5.0f)
                curveTo(3.0f, 3.8954f, 3.8954f, 3.0f, 5.0f, 3.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(15.0f, 3.0f)
                lineTo(15.0f, 21.0f)
            }
        }
    }

    /** Lucide `paperclip` */
    val Paperclip: ImageVector by lazy {
        icon(name = "Paperclip") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 6.0f)
                lineTo(7.586f, 14.586f)
                curveTo(6.8048f, 15.3672f, 6.8048f, 16.6338f, 7.586f, 17.415f)
                curveTo(8.3672f, 18.1962f, 9.6338f, 18.1962f, 10.415f, 17.415f)
                lineTo(18.829f, 8.829f)
                curveTo(20.3911f, 7.2669f, 20.3911f, 4.7341f, 18.829f, 3.172f)
                curveTo(17.2669f, 1.6099f, 14.7341f, 1.6099f, 13.172f, 3.172f)
                lineTo(4.793f, 11.723f)
                curveTo(3.2567f, 13.2345f, 2.649f, 15.4539f, 3.2012f, 17.5372f)
                curveTo(3.7534f, 19.6205f, 5.3805f, 21.2476f, 7.4638f, 21.7998f)
                curveTo(9.5471f, 22.352f, 11.7665f, 21.7443f, 13.278f, 20.208f)
                lineTo(21.657f, 11.657f)
            }
        }
    }

    /** Lucide `pin` */
    val Pin: ImageVector by lazy {
        icon(name = "Pin") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 17.0f)
                lineTo(12.0f, 22.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(9.0f, 10.76f)
                curveTo(8.9996f, 11.5189f, 8.5697f, 12.2123f, 7.89f, 12.55f)
                lineTo(6.11f, 13.45f)
                curveTo(5.4303f, 13.7877f, 5.0004f, 14.4811f, 5.0f, 15.24f)
                lineTo(5.0f, 16.0f)
                curveTo(5.0f, 16.5523f, 5.4477f, 17.0f, 6.0f, 17.0f)
                lineTo(18.0f, 17.0f)
                curveTo(18.5523f, 17.0f, 19.0f, 16.5523f, 19.0f, 16.0f)
                lineTo(19.0f, 15.24f)
                curveTo(18.9996f, 14.4811f, 18.5697f, 13.7877f, 17.89f, 13.45f)
                lineTo(16.11f, 12.55f)
                curveTo(15.4303f, 12.2123f, 15.0004f, 11.5189f, 15.0f, 10.76f)
                lineTo(15.0f, 7.0f)
                curveTo(15.0f, 6.4477f, 15.4477f, 6.0f, 16.0f, 6.0f)
                curveTo(17.1046f, 6.0f, 18.0f, 5.1046f, 18.0f, 4.0f)
                curveTo(18.0f, 2.8954f, 17.1046f, 2.0f, 16.0f, 2.0f)
                lineTo(8.0f, 2.0f)
                curveTo(6.8954f, 2.0f, 6.0f, 2.8954f, 6.0f, 4.0f)
                curveTo(6.0f, 5.1046f, 6.8954f, 6.0f, 8.0f, 6.0f)
                curveTo(8.5523f, 6.0f, 9.0f, 6.4477f, 9.0f, 7.0f)
                close()
            }
        }
    }

    /** Lucide `plus` */
    val Plus: ImageVector by lazy {
        icon(name = "Plus") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(5.0f, 12.0f)
                lineTo(19.0f, 12.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 5.0f)
                lineTo(12.0f, 19.0f)
            }
        }
    }

    /** Lucide `refresh-cw` */
    val RefreshCw: ImageVector by lazy {
        icon(name = "RefreshCw") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(3.0f, 12.0f)
                curveTo(3.0f, 7.0294f, 7.0294f, 3.0f, 12.0f, 3.0f)
                curveTo(14.516f, 3.0095f, 16.931f, 3.9912f, 18.74f, 5.74f)
                lineTo(21.0f, 8.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(21.0f, 3.0f)
                lineTo(21.0f, 8.0f)
                lineTo(16.0f, 8.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(21.0f, 12.0f)
                curveTo(21.0f, 16.9706f, 16.9706f, 21.0f, 12.0f, 21.0f)
                curveTo(9.484f, 20.9905f, 7.069f, 20.0088f, 5.26f, 18.26f)
                lineTo(3.0f, 16.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(8.0f, 16.0f)
                lineTo(3.0f, 16.0f)
                lineTo(3.0f, 21.0f)
            }
        }
    }

    /** Lucide `reply` */
    val Reply: ImageVector by lazy {
        icon(name = "Reply", autoMirror = true) {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(20.0f, 18.0f)
                lineTo(20.0f, 16.0f)
                curveTo(20.0f, 13.7909f, 18.2091f, 12.0f, 16.0f, 12.0f)
                lineTo(4.0f, 12.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(9.0f, 17.0f)
                lineTo(4.0f, 12.0f)
                lineTo(9.0f, 7.0f)
            }
        }
    }

    /** Lucide `scan-qr-code` */
    val ScanQrCode: ImageVector by lazy {
        icon(name = "ScanQrCode") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(17.0f, 12.0f)
                lineTo(17.0f, 16.0f)
                curveTo(17.0f, 16.5523f, 16.5523f, 17.0f, 16.0f, 17.0f)
                lineTo(12.0f, 17.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(17.0f, 3.0f)
                lineTo(19.0f, 3.0f)
                curveTo(20.1046f, 3.0f, 21.0f, 3.8954f, 21.0f, 5.0f)
                lineTo(21.0f, 7.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(17.0f, 8.0f)
                lineTo(17.0f, 7.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(21.0f, 17.0f)
                lineTo(21.0f, 19.0f)
                curveTo(21.0f, 20.1046f, 20.1046f, 21.0f, 19.0f, 21.0f)
                lineTo(17.0f, 21.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(3.0f, 7.0f)
                lineTo(3.0f, 5.0f)
                curveTo(3.0f, 3.8954f, 3.8954f, 3.0f, 5.0f, 3.0f)
                lineTo(7.0f, 3.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(7.0f, 17.0f)
                lineTo(7.01f, 17.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(7.0f, 21.0f)
                lineTo(5.0f, 21.0f)
                curveTo(3.8954f, 21.0f, 3.0f, 20.1046f, 3.0f, 19.0f)
                lineTo(3.0f, 17.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(8.0f, 7.0f)
                lineTo(11.0f, 7.0f)
                curveTo(11.5523f, 7.0f, 12.0f, 7.4477f, 12.0f, 8.0f)
                lineTo(12.0f, 11.0f)
                curveTo(12.0f, 11.5523f, 11.5523f, 12.0f, 11.0f, 12.0f)
                lineTo(8.0f, 12.0f)
                curveTo(7.4477f, 12.0f, 7.0f, 11.5523f, 7.0f, 11.0f)
                lineTo(7.0f, 8.0f)
                curveTo(7.0f, 7.4477f, 7.4477f, 7.0f, 8.0f, 7.0f)
                close()
            }
        }
    }

    /** Lucide `search` */
    val Search: ImageVector by lazy {
        icon(name = "Search") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(21.0f, 21.0f)
                lineTo(16.66f, 16.66f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(19.0f, 11.0f)
                curveTo(19.0f, 15.4183f, 15.4183f, 19.0f, 11.0f, 19.0f)
                curveTo(6.5817f, 19.0f, 3.0f, 15.4183f, 3.0f, 11.0f)
                curveTo(3.0f, 6.5817f, 6.5817f, 3.0f, 11.0f, 3.0f)
                curveTo(15.4183f, 3.0f, 19.0f, 6.5817f, 19.0f, 11.0f)
                close()
            }
        }
    }

    /** Lucide `settings` */
    val Settings: ImageVector by lazy {
        icon(name = "Settings") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(9.671f, 4.136f)
                curveTo(9.7852f, 2.9348f, 10.7939f, 2.0174f, 12.0005f, 2.0174f)
                curveTo(13.2071f, 2.0174f, 14.2158f, 2.9348f, 14.33f, 4.136f)
                curveTo(14.3972f, 4.8959f, 14.8307f, 5.5754f, 15.4915f, 5.9567f)
                curveTo(16.1523f, 6.3379f, 16.9574f, 6.3731f, 17.649f, 6.051f)
                curveTo(18.7452f, 5.5533f, 20.0402f, 5.9686f, 20.6425f, 7.0111f)
                curveTo(21.2448f, 8.0536f, 20.9577f, 9.3829f, 19.979f, 10.084f)
                curveTo(19.3547f, 10.5221f, 18.983f, 11.2369f, 18.983f, 11.9995f)
                curveTo(18.983f, 12.7621f, 19.3547f, 13.477f, 19.979f, 13.915f)
                curveTo(20.9577f, 14.6161f, 21.2448f, 15.9454f, 20.6425f, 16.9879f)
                curveTo(20.0402f, 18.0304f, 18.7452f, 18.4457f, 17.649f, 17.948f)
                curveTo(16.9574f, 17.6259f, 16.1523f, 17.6611f, 15.4915f, 18.0423f)
                curveTo(14.8307f, 18.4236f, 14.3972f, 19.1031f, 14.33f, 19.863f)
                curveTo(14.2158f, 21.0642f, 13.2071f, 21.9816f, 12.0005f, 21.9816f)
                curveTo(10.7939f, 21.9816f, 9.7852f, 21.0642f, 9.671f, 19.863f)
                curveTo(9.6039f, 19.1028f, 9.1703f, 18.423f, 8.5092f, 18.0417f)
                curveTo(7.8482f, 17.6604f, 7.0427f, 17.6254f, 6.351f, 17.948f)
                curveTo(5.2548f, 18.4457f, 3.9598f, 18.0304f, 3.3575f, 16.9879f)
                curveTo(2.7552f, 15.9454f, 3.0423f, 14.6161f, 4.021f, 13.915f)
                curveTo(4.6453f, 13.477f, 5.017f, 12.7621f, 5.017f, 11.9995f)
                curveTo(5.017f, 11.2369f, 4.6453f, 10.5221f, 4.021f, 10.084f)
                curveTo(3.0437f, 9.3826f, 2.7574f, 8.0544f, 3.359f, 7.0127f)
                curveTo(3.9606f, 5.971f, 5.254f, 5.5551f, 6.35f, 6.051f)
                curveTo(7.0416f, 6.3731f, 7.8467f, 6.3379f, 8.5075f, 5.9567f)
                curveTo(9.1683f, 5.5754f, 9.6018f, 4.8959f, 9.669f, 4.136f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(15.0f, 12.0f)
                curveTo(15.0f, 13.6569f, 13.6569f, 15.0f, 12.0f, 15.0f)
                curveTo(10.3431f, 15.0f, 9.0f, 13.6569f, 9.0f, 12.0f)
                curveTo(9.0f, 10.3431f, 10.3431f, 9.0f, 12.0f, 9.0f)
                curveTo(13.6569f, 9.0f, 15.0f, 10.3431f, 15.0f, 12.0f)
                close()
            }
        }
    }

    /** Lucide `share-2` */
    val Share2: ImageVector by lazy {
        icon(name = "Share2") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(21.0f, 5.0f)
                curveTo(21.0f, 6.6569f, 19.6569f, 8.0f, 18.0f, 8.0f)
                curveTo(16.3431f, 8.0f, 15.0f, 6.6569f, 15.0f, 5.0f)
                curveTo(15.0f, 3.3431f, 16.3431f, 2.0f, 18.0f, 2.0f)
                curveTo(19.6569f, 2.0f, 21.0f, 3.3431f, 21.0f, 5.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(9.0f, 12.0f)
                curveTo(9.0f, 13.6569f, 7.6569f, 15.0f, 6.0f, 15.0f)
                curveTo(4.3431f, 15.0f, 3.0f, 13.6569f, 3.0f, 12.0f)
                curveTo(3.0f, 10.3431f, 4.3431f, 9.0f, 6.0f, 9.0f)
                curveTo(7.6569f, 9.0f, 9.0f, 10.3431f, 9.0f, 12.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(21.0f, 19.0f)
                curveTo(21.0f, 20.6569f, 19.6569f, 22.0f, 18.0f, 22.0f)
                curveTo(16.3431f, 22.0f, 15.0f, 20.6569f, 15.0f, 19.0f)
                curveTo(15.0f, 17.3431f, 16.3431f, 16.0f, 18.0f, 16.0f)
                curveTo(19.6569f, 16.0f, 21.0f, 17.3431f, 21.0f, 19.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(8.59f, 13.51f)
                lineTo(15.42f, 17.49f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(15.41f, 6.51f)
                lineTo(8.59f, 10.49f)
            }
        }
    }

    /** Lucide `shield` */
    val Shield: ImageVector by lazy {
        icon(name = "Shield") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(20.0f, 13.0f)
                curveTo(20.0f, 18.0f, 16.5f, 20.5f, 12.34f, 21.95f)
                curveTo(12.1222f, 22.0238f, 11.8855f, 22.0203f, 11.67f, 21.94f)
                curveTo(7.5f, 20.5f, 4.0f, 18.0f, 4.0f, 13.0f)
                lineTo(4.0f, 6.0f)
                curveTo(4.0f, 5.4477f, 4.4477f, 5.0f, 5.0f, 5.0f)
                curveTo(7.0f, 5.0f, 9.5f, 3.8f, 11.24f, 2.28f)
                curveTo(11.6777f, 1.9061f, 12.3223f, 1.9061f, 12.76f, 2.28f)
                curveTo(14.51f, 3.81f, 17.0f, 5.0f, 19.0f, 5.0f)
                curveTo(19.5523f, 5.0f, 20.0f, 5.4477f, 20.0f, 6.0f)
                close()
            }
        }
    }

    /** Lucide `shield-check` */
    val ShieldCheck: ImageVector by lazy {
        icon(name = "ShieldCheck") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(20.0f, 13.0f)
                curveTo(20.0f, 18.0f, 16.5f, 20.5f, 12.34f, 21.95f)
                curveTo(12.1222f, 22.0238f, 11.8855f, 22.0203f, 11.67f, 21.94f)
                curveTo(7.5f, 20.5f, 4.0f, 18.0f, 4.0f, 13.0f)
                lineTo(4.0f, 6.0f)
                curveTo(4.0f, 5.4477f, 4.4477f, 5.0f, 5.0f, 5.0f)
                curveTo(7.0f, 5.0f, 9.5f, 3.8f, 11.24f, 2.28f)
                curveTo(11.6777f, 1.9061f, 12.3223f, 1.9061f, 12.76f, 2.28f)
                curveTo(14.51f, 3.81f, 17.0f, 5.0f, 19.0f, 5.0f)
                curveTo(19.5523f, 5.0f, 20.0f, 5.4477f, 20.0f, 6.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(9.0f, 12.0f)
                lineTo(11.0f, 14.0f)
                lineTo(15.0f, 10.0f)
            }
        }
    }

    /** Lucide `smartphone` */
    val Smartphone: ImageVector by lazy {
        icon(name = "Smartphone") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(8.0f, 2.0f)
                lineTo(16.0f, 2.0f)
                curveTo(17.1046f, 2.0f, 18.0f, 2.8954f, 18.0f, 4.0f)
                lineTo(18.0f, 20.0f)
                curveTo(18.0f, 21.1046f, 17.1046f, 22.0f, 16.0f, 22.0f)
                lineTo(8.0f, 22.0f)
                curveTo(6.8954f, 22.0f, 6.0f, 21.1046f, 6.0f, 20.0f)
                lineTo(6.0f, 4.0f)
                curveTo(6.0f, 2.8954f, 6.8954f, 2.0f, 8.0f, 2.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 18.0f)
                lineTo(12.01f, 18.0f)
            }
        }
    }

    /** Lucide `square` */
    val Square: ImageVector by lazy {
        icon(name = "Square") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(5.0f, 3.0f)
                lineTo(19.0f, 3.0f)
                curveTo(20.1046f, 3.0f, 21.0f, 3.8954f, 21.0f, 5.0f)
                lineTo(21.0f, 19.0f)
                curveTo(21.0f, 20.1046f, 20.1046f, 21.0f, 19.0f, 21.0f)
                lineTo(5.0f, 21.0f)
                curveTo(3.8954f, 21.0f, 3.0f, 20.1046f, 3.0f, 19.0f)
                lineTo(3.0f, 5.0f)
                curveTo(3.0f, 3.8954f, 3.8954f, 3.0f, 5.0f, 3.0f)
                close()
            }
        }
    }

    /** Lucide `square-check` */
    val SquareCheck: ImageVector by lazy {
        icon(name = "SquareCheck") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(5.0f, 3.0f)
                lineTo(19.0f, 3.0f)
                curveTo(20.1046f, 3.0f, 21.0f, 3.8954f, 21.0f, 5.0f)
                lineTo(21.0f, 19.0f)
                curveTo(21.0f, 20.1046f, 20.1046f, 21.0f, 19.0f, 21.0f)
                lineTo(5.0f, 21.0f)
                curveTo(3.8954f, 21.0f, 3.0f, 20.1046f, 3.0f, 19.0f)
                lineTo(3.0f, 5.0f)
                curveTo(3.0f, 3.8954f, 3.8954f, 3.0f, 5.0f, 3.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 9.0f)
                lineTo(10.5f, 14.5f)
                lineTo(8.0f, 12.0f)
            }
        }
    }

    /** Lucide `square-pen` */
    val SquarePen: ImageVector by lazy {
        icon(name = "SquarePen") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 3.0f)
                lineTo(5.0f, 3.0f)
                curveTo(3.8954f, 3.0f, 3.0f, 3.8954f, 3.0f, 5.0f)
                lineTo(3.0f, 19.0f)
                curveTo(3.0f, 20.1046f, 3.8954f, 21.0f, 5.0f, 21.0f)
                lineTo(19.0f, 21.0f)
                curveTo(20.1046f, 21.0f, 21.0f, 20.1046f, 21.0f, 19.0f)
                lineTo(21.0f, 12.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(18.375f, 2.625f)
                curveTo(19.2034f, 1.7966f, 20.5466f, 1.7966f, 21.375f, 2.625f)
                curveTo(22.2034f, 3.4534f, 22.2034f, 4.7966f, 21.375f, 5.625f)
                lineTo(12.362f, 14.639f)
                curveTo(12.1245f, 14.8762f, 11.8312f, 15.0499f, 11.509f, 15.144f)
                lineTo(8.636f, 15.984f)
                curveTo(8.4607f, 16.0351f, 8.2715f, 15.9866f, 8.1424f, 15.8576f)
                curveTo(8.0134f, 15.7285f, 7.9649f, 15.5393f, 8.016f, 15.364f)
                lineTo(8.856f, 12.491f)
                curveTo(8.9505f, 12.1691f, 9.1245f, 11.8761f, 9.362f, 11.639f)
                close()
            }
        }
    }

    /** Lucide `sun` */
    val Sun: ImageVector by lazy {
        icon(name = "Sun") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 12.0f)
                curveTo(16.0f, 14.2091f, 14.2091f, 16.0f, 12.0f, 16.0f)
                curveTo(9.7909f, 16.0f, 8.0f, 14.2091f, 8.0f, 12.0f)
                curveTo(8.0f, 9.7909f, 9.7909f, 8.0f, 12.0f, 8.0f)
                curveTo(14.2091f, 8.0f, 16.0f, 9.7909f, 16.0f, 12.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 2.0f)
                lineTo(12.0f, 4.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 20.0f)
                lineTo(12.0f, 22.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4.93f, 4.93f)
                lineTo(6.34f, 6.34f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(17.66f, 17.66f)
                lineTo(19.07f, 19.07f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(2.0f, 12.0f)
                lineTo(4.0f, 12.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(20.0f, 12.0f)
                lineTo(22.0f, 12.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(6.34f, 17.66f)
                lineTo(4.93f, 19.07f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(19.07f, 4.93f)
                lineTo(17.66f, 6.34f)
            }
        }
    }

    /** Lucide `sun-moon` */
    val SunMoon: ImageVector by lazy {
        icon(name = "SunMoon") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 2.0f)
                lineTo(12.0f, 4.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(14.837f, 16.385f)
                curveTo(14.1553f, 19.2609f, 11.4807f, 21.2119f, 8.534f, 20.983f)
                curveTo(5.5873f, 20.754f, 3.2463f, 18.4133f, 3.0169f, 15.4666f)
                curveTo(2.7875f, 12.5199f, 4.7382f, 9.8451f, 7.614f, 9.163f)
                curveTo(8.238f, 9.016f, 8.584f, 9.823f, 8.329f, 10.411f)
                curveTo(7.6776f, 11.9168f, 8.0119f, 13.6677f, 9.1721f, 14.8277f)
                curveTo(10.3323f, 15.9878f, 12.0833f, 16.3217f, 13.589f, 15.67f)
                curveTo(14.178f, 15.415f, 14.985f, 15.76f, 14.837f, 16.385f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 12.0f)
                curveTo(16.0f, 9.7909f, 14.2091f, 8.0f, 12.0f, 8.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(19.0f, 5.0f)
                lineTo(17.744f, 6.256f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(20.0f, 12.0f)
                lineTo(22.0f, 12.0f)
            }
        }
    }

    /** Lucide `text-select` */
    val TextSelect: ImageVector by lazy {
        icon(name = "TextSelect") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(14.0f, 21.0f)
                lineTo(15.0f, 21.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(14.0f, 3.0f)
                lineTo(15.0f, 3.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(19.0f, 3.0f)
                curveTo(20.1046f, 3.0f, 21.0f, 3.8954f, 21.0f, 5.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(21.0f, 14.0f)
                lineTo(21.0f, 15.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(21.0f, 19.0f)
                curveTo(21.0f, 20.1046f, 20.1046f, 21.0f, 19.0f, 21.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(21.0f, 9.0f)
                lineTo(21.0f, 10.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(3.0f, 14.0f)
                lineTo(3.0f, 15.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(3.0f, 9.0f)
                lineTo(3.0f, 10.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(5.0f, 21.0f)
                curveTo(3.8954f, 21.0f, 3.0f, 20.1046f, 3.0f, 19.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(5.0f, 3.0f)
                curveTo(3.8954f, 3.0f, 3.0f, 3.8954f, 3.0f, 5.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(7.0f, 12.0f)
                lineTo(17.0f, 12.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(7.0f, 16.0f)
                lineTo(13.0f, 16.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(7.0f, 8.0f)
                lineTo(15.0f, 8.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(9.0f, 21.0f)
                lineTo(10.0f, 21.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(9.0f, 3.0f)
                lineTo(10.0f, 3.0f)
            }
        }
    }

    /** Lucide `trash-2` */
    val Trash2: ImageVector by lazy {
        icon(name = "Trash2") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(10.0f, 11.0f)
                lineTo(10.0f, 17.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(14.0f, 11.0f)
                lineTo(14.0f, 17.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(19.0f, 6.0f)
                lineTo(19.0f, 20.0f)
                curveTo(19.0f, 21.1046f, 18.1046f, 22.0f, 17.0f, 22.0f)
                lineTo(7.0f, 22.0f)
                curveTo(5.8954f, 22.0f, 5.0f, 21.1046f, 5.0f, 20.0f)
                lineTo(5.0f, 6.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(3.0f, 6.0f)
                lineTo(21.0f, 6.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(8.0f, 6.0f)
                lineTo(8.0f, 4.0f)
                curveTo(8.0f, 2.8954f, 8.8954f, 2.0f, 10.0f, 2.0f)
                lineTo(14.0f, 2.0f)
                curveTo(15.1046f, 2.0f, 16.0f, 2.8954f, 16.0f, 4.0f)
                lineTo(16.0f, 6.0f)
            }
        }
    }

    /** Lucide `user` */
    val User: ImageVector by lazy {
        icon(name = "User") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(19.0f, 21.0f)
                lineTo(19.0f, 19.0f)
                curveTo(19.0f, 16.7909f, 17.2091f, 15.0f, 15.0f, 15.0f)
                lineTo(9.0f, 15.0f)
                curveTo(6.7909f, 15.0f, 5.0f, 16.7909f, 5.0f, 19.0f)
                lineTo(5.0f, 21.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 7.0f)
                curveTo(16.0f, 9.2091f, 14.2091f, 11.0f, 12.0f, 11.0f)
                curveTo(9.7909f, 11.0f, 8.0f, 9.2091f, 8.0f, 7.0f)
                curveTo(8.0f, 4.7909f, 9.7909f, 3.0f, 12.0f, 3.0f)
                curveTo(14.2091f, 3.0f, 16.0f, 4.7909f, 16.0f, 7.0f)
                close()
            }
        }
    }

    /** Lucide `user-plus` */
    val UserPlus: ImageVector by lazy {
        icon(name = "UserPlus") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 21.0f)
                lineTo(16.0f, 19.0f)
                curveTo(16.0f, 16.7909f, 14.2091f, 15.0f, 12.0f, 15.0f)
                lineTo(6.0f, 15.0f)
                curveTo(3.7909f, 15.0f, 2.0f, 16.7909f, 2.0f, 19.0f)
                lineTo(2.0f, 21.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(13.0f, 7.0f)
                curveTo(13.0f, 9.2091f, 11.2091f, 11.0f, 9.0f, 11.0f)
                curveTo(6.7909f, 11.0f, 5.0f, 9.2091f, 5.0f, 7.0f)
                curveTo(5.0f, 4.7909f, 6.7909f, 3.0f, 9.0f, 3.0f)
                curveTo(11.2091f, 3.0f, 13.0f, 4.7909f, 13.0f, 7.0f)
                close()
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(19.0f, 8.0f)
                lineTo(19.0f, 14.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(22.0f, 11.0f)
                lineTo(16.0f, 11.0f)
            }
        }
    }

    /** Lucide `users` */
    val Users: ImageVector by lazy {
        icon(name = "Users") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 21.0f)
                lineTo(16.0f, 19.0f)
                curveTo(16.0f, 16.7909f, 14.2091f, 15.0f, 12.0f, 15.0f)
                lineTo(6.0f, 15.0f)
                curveTo(3.7909f, 15.0f, 2.0f, 16.7909f, 2.0f, 19.0f)
                lineTo(2.0f, 21.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(16.0f, 3.128f)
                curveTo(17.7642f, 3.5854f, 18.9962f, 5.1775f, 18.9962f, 7.0f)
                curveTo(18.9962f, 8.8225f, 17.7642f, 10.4146f, 16.0f, 10.872f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(22.0f, 21.0f)
                lineTo(22.0f, 19.0f)
                curveTo(21.9986f, 17.1771f, 20.765f, 15.5857f, 19.0f, 15.13f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(13.0f, 7.0f)
                curveTo(13.0f, 9.2091f, 11.2091f, 11.0f, 9.0f, 11.0f)
                curveTo(6.7909f, 11.0f, 5.0f, 9.2091f, 5.0f, 7.0f)
                curveTo(5.0f, 4.7909f, 6.7909f, 3.0f, 9.0f, 3.0f)
                curveTo(11.2091f, 3.0f, 13.0f, 4.7909f, 13.0f, 7.0f)
                close()
            }
        }
    }

    /** Lucide `wifi` */
    val Wifi: ImageVector by lazy {
        icon(name = "Wifi") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12.0f, 20.0f)
                lineTo(12.01f, 20.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(2.0f, 8.82f)
                curveTo(7.694f, 3.7271f, 16.306f, 3.7271f, 22.0f, 8.82f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(5.0f, 12.859f)
                curveTo(8.8884f, 9.0476f, 15.1116f, 9.0476f, 19.0f, 12.859f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(8.5f, 16.429f)
                curveTo(10.4442f, 14.5233f, 13.5558f, 14.5233f, 15.5f, 16.429f)
            }
        }
    }

    /** Lucide `x` */
    val X: ImageVector by lazy {
        icon(name = "X") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(18.0f, 6.0f)
                lineTo(6.0f, 18.0f)
            }
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(6.0f, 6.0f)
                lineTo(18.0f, 18.0f)
            }
        }
    }

    /** Lucide `zap` */
    val Zap: ImageVector by lazy {
        icon(name = "Zap") {
            path(stroke = Ink, strokeLineWidth = 2.0f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4.0f, 14.0f)
                curveTo(3.6137f, 14.0013f, 3.2613f, 13.7801f, 3.0945f, 13.4317f)
                curveTo(2.9278f, 13.0832f, 2.9767f, 12.67f, 3.22f, 12.37f)
                lineTo(13.12f, 2.17f)
                curveTo(13.273f, 1.9935f, 13.5278f, 1.9463f, 13.7337f, 2.0565f)
                curveTo(13.9397f, 2.1667f, 14.042f, 2.4048f, 13.98f, 2.63f)
                lineTo(12.06f, 8.65f)
                curveTo(11.9451f, 8.9576f, 11.9885f, 9.302f, 12.1761f, 9.5714f)
                curveTo(12.3637f, 9.8409f, 12.6717f, 10.0011f, 13.0f, 10.0f)
                lineTo(20.0f, 10.0f)
                curveTo(20.3863f, 9.9987f, 20.7387f, 10.2199f, 20.9055f, 10.5683f)
                curveTo(21.0722f, 10.9168f, 21.0233f, 11.33f, 20.78f, 11.63f)
                lineTo(10.88f, 21.83f)
                curveTo(10.7271f, 22.0065f, 10.4722f, 22.0537f, 10.2663f, 21.9435f)
                curveTo(10.0603f, 21.8333f, 9.9581f, 21.5952f, 10.02f, 21.37f)
                lineTo(11.94f, 15.35f)
                curveTo(12.0549f, 15.0424f, 12.0115f, 14.698f, 11.8239f, 14.4286f)
                curveTo(11.6363f, 14.1591f, 11.3283f, 13.9989f, 11.0f, 14.0f)
                close()
            }
        }
    }

}
