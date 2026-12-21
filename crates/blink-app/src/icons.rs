//! Unified Lucide v1.93.0 UI icons (ISC license).
//!
//! Generated from `assets/icons/lucide/*.svg` via `cargo run -p xtask -- gen-icons`.
//! Do not edit by hand.

#![allow(dead_code, clippy::excessive_precision)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use cpui::{Bitmap, Color, FillRule, LineCap, LineJoin, Painter, Path, StrokeStyle, Ui};

const ATLAS_PNG: &[u8] = include_bytes!("../../../assets/icons/lucide-atlas.png");
const TILE_SIZE: u32 = 64;
const TILE_PIXELS: usize = (TILE_SIZE as usize) * (TILE_SIZE as usize);
const VIEWBOX: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub(crate) enum BlinkIcon {
    /// Lucide `arrow-down`
    ArrowDown = 0,
    /// Lucide `arrow-left`
    ArrowLeft = 1,
    /// Lucide `arrow-up`
    ArrowUp = 2,
    /// Lucide `bell-ring`
    BellRing = 3,
    /// Lucide `bookmark`
    Bookmark = 4,
    /// Lucide `check`
    Check = 5,
    /// Lucide `check-check`
    CheckCheck = 6,
    /// Lucide `circle-alert`
    CircleAlert = 7,
    /// Lucide `clipboard`
    Clipboard = 8,
    /// Lucide `clipboard-paste`
    ClipboardPaste = 9,
    /// Lucide `clock`
    Clock = 10,
    /// Lucide `code`
    Code = 11,
    /// Lucide `copy`
    Copy = 12,
    /// Lucide `download`
    Download = 13,
    /// Lucide `ellipsis`
    Ellipsis = 14,
    /// Lucide `eye`
    Eye = 15,
    /// Lucide `eye-off`
    EyeOff = 16,
    /// Lucide `file`
    File = 17,
    /// Lucide `file-archive`
    FileArchive = 18,
    /// Lucide `file-code`
    FileCode = 19,
    /// Lucide `file-text`
    FileText = 20,
    /// Lucide `flashlight`
    Flashlight = 21,
    /// Lucide `flashlight-off`
    FlashlightOff = 22,
    /// Lucide `folder`
    Folder = 23,
    /// Lucide `folder-open`
    FolderOpen = 24,
    /// Lucide `forward`
    Forward = 25,
    /// Lucide `globe`
    Globe = 26,
    /// Lucide `heart`
    Heart = 27,
    /// Lucide `image`
    Image = 28,
    /// Lucide `key-round`
    KeyRound = 29,
    /// Lucide `laptop`
    Laptop = 30,
    /// Lucide `layout-grid`
    LayoutGrid = 31,
    /// Lucide `link`
    Link = 32,
    /// Lucide `loader-circle`
    LoaderCircle = 33,
    /// Lucide `lock`
    Lock = 34,
    /// Lucide `message-square`
    MessageSquare = 35,
    /// Lucide `minus`
    Minus = 36,
    /// Lucide `monitor`
    Monitor = 37,
    /// Lucide `monitor-smartphone`
    MonitorSmartphone = 38,
    /// Lucide `moon`
    Moon = 39,
    /// Lucide `panel-right`
    PanelRight = 40,
    /// Lucide `paperclip`
    Paperclip = 41,
    /// Lucide `pin`
    Pin = 42,
    /// Lucide `plus`
    Plus = 43,
    /// Lucide `refresh-cw`
    RefreshCw = 44,
    /// Lucide `reply`
    Reply = 45,
    /// Lucide `scan-qr-code`
    ScanQrCode = 46,
    /// Lucide `search`
    Search = 47,
    /// Lucide `settings`
    Settings = 48,
    /// Lucide `share-2`
    Share2 = 49,
    /// Lucide `shield`
    Shield = 50,
    /// Lucide `shield-check`
    ShieldCheck = 51,
    /// Lucide `smartphone`
    Smartphone = 52,
    /// Lucide `square`
    Square = 53,
    /// Lucide `square-check`
    SquareCheck = 54,
    /// Lucide `square-pen`
    SquarePen = 55,
    /// Lucide `sun`
    Sun = 56,
    /// Lucide `sun-moon`
    SunMoon = 57,
    /// Lucide `text-select`
    TextSelect = 58,
    /// Lucide `trash-2`
    Trash2 = 59,
    /// Lucide `user`
    User = 60,
    /// Lucide `user-plus`
    UserPlus = 61,
    /// Lucide `users`
    Users = 62,
    /// Lucide `wifi`
    Wifi = 63,
    /// Lucide `x`
    X = 64,
    /// Lucide `zap`
    Zap = 65,
}

#[derive(Clone, Copy)]
enum Op {
    M(f32, f32),
    L(f32, f32),
    Q(f32, f32, f32, f32),
    C(f32, f32, f32, f32, f32, f32),
    Z,
}

struct Shape {
    fill: bool,
    stroke: bool,
    stroke_width: f32,
    ops: &'static [Op],
}

impl BlinkIcon {
    pub(crate) const ALL: &'static [BlinkIcon] = &[
        BlinkIcon::ArrowDown,
        BlinkIcon::ArrowLeft,
        BlinkIcon::ArrowUp,
        BlinkIcon::BellRing,
        BlinkIcon::Bookmark,
        BlinkIcon::Check,
        BlinkIcon::CheckCheck,
        BlinkIcon::CircleAlert,
        BlinkIcon::Clipboard,
        BlinkIcon::ClipboardPaste,
        BlinkIcon::Clock,
        BlinkIcon::Code,
        BlinkIcon::Copy,
        BlinkIcon::Download,
        BlinkIcon::Ellipsis,
        BlinkIcon::Eye,
        BlinkIcon::EyeOff,
        BlinkIcon::File,
        BlinkIcon::FileArchive,
        BlinkIcon::FileCode,
        BlinkIcon::FileText,
        BlinkIcon::Flashlight,
        BlinkIcon::FlashlightOff,
        BlinkIcon::Folder,
        BlinkIcon::FolderOpen,
        BlinkIcon::Forward,
        BlinkIcon::Globe,
        BlinkIcon::Heart,
        BlinkIcon::Image,
        BlinkIcon::KeyRound,
        BlinkIcon::Laptop,
        BlinkIcon::LayoutGrid,
        BlinkIcon::Link,
        BlinkIcon::LoaderCircle,
        BlinkIcon::Lock,
        BlinkIcon::MessageSquare,
        BlinkIcon::Minus,
        BlinkIcon::Monitor,
        BlinkIcon::MonitorSmartphone,
        BlinkIcon::Moon,
        BlinkIcon::PanelRight,
        BlinkIcon::Paperclip,
        BlinkIcon::Pin,
        BlinkIcon::Plus,
        BlinkIcon::RefreshCw,
        BlinkIcon::Reply,
        BlinkIcon::ScanQrCode,
        BlinkIcon::Search,
        BlinkIcon::Settings,
        BlinkIcon::Share2,
        BlinkIcon::Shield,
        BlinkIcon::ShieldCheck,
        BlinkIcon::Smartphone,
        BlinkIcon::Square,
        BlinkIcon::SquareCheck,
        BlinkIcon::SquarePen,
        BlinkIcon::Sun,
        BlinkIcon::SunMoon,
        BlinkIcon::TextSelect,
        BlinkIcon::Trash2,
        BlinkIcon::User,
        BlinkIcon::UserPlus,
        BlinkIcon::Users,
        BlinkIcon::Wifi,
        BlinkIcon::X,
        BlinkIcon::Zap,
    ];

    fn shapes(self) -> &'static [Shape] {
        use Op::*;
        match self {
            BlinkIcon::ArrowDown => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 5.0),
                    L(12.0, 19.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(19.0, 12.0),
                    L(12.0, 19.0),
                    L(5.0, 12.0),
                ] },
            ],
            BlinkIcon::ArrowLeft => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 19.0),
                    L(5.0, 12.0),
                    L(12.0, 5.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(19.0, 12.0),
                    L(5.0, 12.0),
                ] },
            ],
            BlinkIcon::ArrowUp => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(5.0, 12.0),
                    L(12.0, 5.0),
                    L(19.0, 12.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 19.0),
                    L(12.0, 5.0),
                ] },
            ],
            BlinkIcon::BellRing => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(10.268, 21.0),
                    C(10.6253, 21.6188, 11.2855, 21.9999, 12.0, 21.9999),
                    C(12.7145, 21.9999, 13.3747, 21.6188, 13.732, 21.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(22.0, 8.0),
                    C(22.0, 5.7, 21.2, 3.7, 20.0, 2.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(3.262, 15.326),
                    C(2.9951, 15.6185, 2.926, 16.041, 3.0857, 16.4034),
                    C(3.2455, 16.7658, 3.604, 16.9997, 4.0, 17.0),
                    L(20.0, 17.0),
                    C(20.396, 17.0001, 20.7547, 16.7666, 20.9149, 16.4045),
                    C(21.0751, 16.0424, 21.0065, 15.6199, 20.74, 15.327),
                    C(19.41, 13.956, 18.0, 12.499, 18.0, 8.0),
                    C(18.0, 4.6863, 15.3137, 2.0, 12.0, 2.0),
                    C(8.6863, 2.0, 6.0, 4.6863, 6.0, 8.0),
                    C(6.0, 12.499, 4.589, 13.956, 3.262, 15.326),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(4.0, 2.0),
                    C(2.8, 3.7, 2.0, 5.7, 2.0, 8.0),
                ] },
            ],
            BlinkIcon::Bookmark => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(17.0, 3.0),
                    C(18.1046, 3.0, 19.0, 3.8954, 19.0, 5.0),
                    L(19.0, 20.0),
                    C(18.9999, 20.3564, 18.8101, 20.6858, 18.5019, 20.8646),
                    C(18.1936, 21.0435, 17.8135, 21.0448, 17.504, 20.868),
                    L(12.992, 18.29),
                    C(12.3773, 17.9389, 11.6227, 17.9389, 11.008, 18.29),
                    L(6.496, 20.868),
                    C(6.1865, 21.0448, 5.8064, 21.0435, 5.4981, 20.8646),
                    C(5.1899, 20.6858, 5.0001, 20.3564, 5.0, 20.0),
                    L(5.0, 5.0),
                    C(5.0, 3.8954, 5.8954, 3.0, 7.0, 3.0),
                    Z,
                ] },
            ],
            BlinkIcon::Check => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(20.0, 6.0),
                    L(9.0, 17.0),
                    L(4.0, 12.0),
                ] },
            ],
            BlinkIcon::CheckCheck => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(18.0, 6.0),
                    L(7.0, 17.0),
                    L(2.0, 12.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(22.0, 10.0),
                    L(14.5, 17.5),
                    L(13.0, 16.0),
                ] },
            ],
            BlinkIcon::CircleAlert => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(22.0, 12.0),
                    C(22.0, 17.5228, 17.5228, 22.0, 12.0, 22.0),
                    C(6.4772, 22.0, 2.0, 17.5228, 2.0, 12.0),
                    C(2.0, 6.4772, 6.4772, 2.0, 12.0, 2.0),
                    C(17.5228, 2.0, 22.0, 6.4772, 22.0, 12.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 8.0),
                    L(12.0, 12.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 16.0),
                    L(12.01, 16.0),
                ] },
            ],
            BlinkIcon::Clipboard => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(9.0, 2.0),
                    L(15.0, 2.0),
                    C(15.5523, 2.0, 16.0, 2.4477, 16.0, 3.0),
                    L(16.0, 5.0),
                    C(16.0, 5.5523, 15.5523, 6.0, 15.0, 6.0),
                    L(9.0, 6.0),
                    C(8.4477, 6.0, 8.0, 5.5523, 8.0, 5.0),
                    L(8.0, 3.0),
                    C(8.0, 2.4477, 8.4477, 2.0, 9.0, 2.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 4.0),
                    L(18.0, 4.0),
                    C(19.1046, 4.0, 20.0, 4.8954, 20.0, 6.0),
                    L(20.0, 20.0),
                    C(20.0, 21.1046, 19.1046, 22.0, 18.0, 22.0),
                    L(6.0, 22.0),
                    C(4.8954, 22.0, 4.0, 21.1046, 4.0, 20.0),
                    L(4.0, 6.0),
                    C(4.0, 4.8954, 4.8954, 4.0, 6.0, 4.0),
                    L(8.0, 4.0),
                ] },
            ],
            BlinkIcon::ClipboardPaste => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 14.0),
                    L(20.0, 14.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 4.0),
                    L(18.0, 4.0),
                    C(19.1046, 4.0, 20.0, 4.8954, 20.0, 6.0),
                    L(20.0, 8.37),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(17.0, 17.0),
                    L(20.0, 14.0),
                    L(17.0, 11.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(8.0, 4.0),
                    L(6.0, 4.0),
                    C(4.8954, 4.0, 4.0, 4.8954, 4.0, 6.0),
                    L(4.0, 20.0),
                    C(4.0, 21.1046, 4.8954, 22.0, 6.0, 22.0),
                    L(18.0, 22.0),
                    C(19.1046, 22.0, 20.0, 21.1046, 20.0, 20.0),
                    L(20.0, 19.63),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(9.0, 2.0),
                    L(15.0, 2.0),
                    C(15.5523, 2.0, 16.0, 2.4477, 16.0, 3.0),
                    L(16.0, 5.0),
                    C(16.0, 5.5523, 15.5523, 6.0, 15.0, 6.0),
                    L(9.0, 6.0),
                    C(8.4477, 6.0, 8.0, 5.5523, 8.0, 5.0),
                    L(8.0, 3.0),
                    C(8.0, 2.4477, 8.4477, 2.0, 9.0, 2.0),
                    Z,
                ] },
            ],
            BlinkIcon::Clock => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(22.0, 12.0),
                    C(22.0, 17.5228, 17.5228, 22.0, 12.0, 22.0),
                    C(6.4772, 22.0, 2.0, 17.5228, 2.0, 12.0),
                    C(2.0, 6.4772, 6.4772, 2.0, 12.0, 2.0),
                    C(17.5228, 2.0, 22.0, 6.4772, 22.0, 12.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 6.0),
                    L(12.0, 12.0),
                    L(16.0, 14.0),
                ] },
            ],
            BlinkIcon::Code => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 18.0),
                    L(22.0, 12.0),
                    L(16.0, 6.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(8.0, 6.0),
                    L(2.0, 12.0),
                    L(8.0, 18.0),
                ] },
            ],
            BlinkIcon::Copy => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(10.0, 8.0),
                    L(20.0, 8.0),
                    C(21.1046, 8.0, 22.0, 8.8954, 22.0, 10.0),
                    L(22.0, 20.0),
                    C(22.0, 21.1046, 21.1046, 22.0, 20.0, 22.0),
                    L(10.0, 22.0),
                    C(8.8954, 22.0, 8.0, 21.1046, 8.0, 20.0),
                    L(8.0, 10.0),
                    C(8.0, 8.8954, 8.8954, 8.0, 10.0, 8.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(4.0, 16.0),
                    C(2.9, 16.0, 2.0, 15.1, 2.0, 14.0),
                    L(2.0, 4.0),
                    C(2.0, 2.9, 2.9, 2.0, 4.0, 2.0),
                    L(14.0, 2.0),
                    C(15.1, 2.0, 16.0, 2.9, 16.0, 4.0),
                ] },
            ],
            BlinkIcon::Download => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 15.0),
                    L(12.0, 3.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(21.0, 15.0),
                    L(21.0, 19.0),
                    C(21.0, 20.1046, 20.1046, 21.0, 19.0, 21.0),
                    L(5.0, 21.0),
                    C(3.8954, 21.0, 3.0, 20.1046, 3.0, 19.0),
                    L(3.0, 15.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(7.0, 10.0),
                    L(12.0, 15.0),
                    L(17.0, 10.0),
                ] },
            ],
            BlinkIcon::Ellipsis => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(13.0, 12.0),
                    C(13.0, 12.5523, 12.5523, 13.0, 12.0, 13.0),
                    C(11.4477, 13.0, 11.0, 12.5523, 11.0, 12.0),
                    C(11.0, 11.4477, 11.4477, 11.0, 12.0, 11.0),
                    C(12.5523, 11.0, 13.0, 11.4477, 13.0, 12.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(20.0, 12.0),
                    C(20.0, 12.5523, 19.5523, 13.0, 19.0, 13.0),
                    C(18.4477, 13.0, 18.0, 12.5523, 18.0, 12.0),
                    C(18.0, 11.4477, 18.4477, 11.0, 19.0, 11.0),
                    C(19.5523, 11.0, 20.0, 11.4477, 20.0, 12.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(6.0, 12.0),
                    C(6.0, 12.5523, 5.5523, 13.0, 5.0, 13.0),
                    C(4.4477, 13.0, 4.0, 12.5523, 4.0, 12.0),
                    C(4.0, 11.4477, 4.4477, 11.0, 5.0, 11.0),
                    C(5.5523, 11.0, 6.0, 11.4477, 6.0, 12.0),
                    Z,
                ] },
            ],
            BlinkIcon::Eye => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(2.062, 12.348),
                    C(1.9787, 12.1235, 1.9787, 11.8765, 2.062, 11.652),
                    C(3.722, 7.6269, 7.646, 5.0006, 12.0, 5.0006),
                    C(16.354, 5.0006, 20.278, 7.6269, 21.938, 11.652),
                    C(22.0213, 11.8765, 22.0213, 12.1235, 21.938, 12.348),
                    C(20.278, 16.3731, 16.354, 18.9994, 12.0, 18.9994),
                    C(7.646, 18.9994, 3.722, 16.3731, 2.062, 12.348),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(15.0, 12.0),
                    C(15.0, 13.6569, 13.6569, 15.0, 12.0, 15.0),
                    C(10.3431, 15.0, 9.0, 13.6569, 9.0, 12.0),
                    C(9.0, 10.3431, 10.3431, 9.0, 12.0, 9.0),
                    C(13.6569, 9.0, 15.0, 10.3431, 15.0, 12.0),
                    Z,
                ] },
            ],
            BlinkIcon::EyeOff => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(10.733, 5.076),
                    C(15.5201, 4.5055, 20.1012, 7.1936, 21.938, 11.651),
                    C(22.0213, 11.8755, 22.0213, 12.1225, 21.938, 12.347),
                    C(21.5705, 13.238, 21.0848, 14.0755, 20.494, 14.837),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(14.084, 14.158),
                    C(12.9069, 15.2949, 11.0357, 15.2787, 9.8785, 14.1215),
                    C(8.7213, 12.9643, 8.7051, 11.0931, 9.842, 9.916),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(17.479, 17.499),
                    C(14.7949, 19.0889, 11.5525, 19.4345, 8.5936, 18.4459),
                    C(5.6348, 17.4573, 3.2513, 15.2321, 2.062, 12.348),
                    C(1.9787, 12.1235, 1.9787, 11.8765, 2.062, 11.652),
                    C(2.9486, 9.5019, 4.5087, 7.6972, 6.508, 6.509),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(2.0, 2.0),
                    L(22.0, 22.0),
                ] },
            ],
            BlinkIcon::File => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(6.0, 22.0),
                    C(4.8954, 22.0, 4.0, 21.1046, 4.0, 20.0),
                    L(4.0, 4.0),
                    C(4.0, 2.8954, 4.8954, 2.0, 6.0, 2.0),
                    L(14.0, 2.0),
                    C(14.6394, 1.999, 15.2527, 2.2531, 15.704, 2.706),
                    L(19.292, 6.294),
                    C(19.7461, 6.7454, 20.001, 7.3597, 20.0, 8.0),
                    L(20.0, 20.0),
                    C(20.0, 21.1046, 19.1046, 22.0, 18.0, 22.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(14.0, 2.0),
                    L(14.0, 7.0),
                    C(14.0, 7.5523, 14.4477, 8.0, 15.0, 8.0),
                    L(20.0, 8.0),
                ] },
            ],
            BlinkIcon::FileArchive => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(13.659, 22.0),
                    L(18.0, 22.0),
                    C(19.1046, 22.0, 20.0, 21.1046, 20.0, 20.0),
                    L(20.0, 8.0),
                    C(20.0016, 7.3599, 19.7474, 6.7458, 19.294, 6.294),
                    L(15.706, 2.706),
                    C(15.2542, 2.2526, 14.6401, 1.9984, 14.0, 2.0),
                    L(6.0, 2.0),
                    C(4.8954, 2.0, 4.0, 2.8954, 4.0, 4.0),
                    L(4.0, 15.5),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(14.0, 2.0),
                    L(14.0, 7.0),
                    C(14.0, 7.5523, 14.4477, 8.0, 15.0, 8.0),
                    L(20.0, 8.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(8.0, 12.0),
                    L(8.0, 11.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(8.0, 18.0),
                    L(8.0, 16.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(8.0, 7.0),
                    L(8.0, 6.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(10.0, 20.0),
                    C(10.0, 21.1046, 9.1046, 22.0, 8.0, 22.0),
                    C(6.8954, 22.0, 6.0, 21.1046, 6.0, 20.0),
                    C(6.0, 18.8954, 6.8954, 18.0, 8.0, 18.0),
                    C(9.1046, 18.0, 10.0, 18.8954, 10.0, 20.0),
                    Z,
                ] },
            ],
            BlinkIcon::FileCode => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(6.0, 22.0),
                    C(4.8954, 22.0, 4.0, 21.1046, 4.0, 20.0),
                    L(4.0, 4.0),
                    C(4.0, 2.8954, 4.8954, 2.0, 6.0, 2.0),
                    L(14.0, 2.0),
                    C(14.6394, 1.999, 15.2527, 2.2531, 15.704, 2.706),
                    L(19.292, 6.294),
                    C(19.7461, 6.7454, 20.001, 7.3597, 20.0, 8.0),
                    L(20.0, 20.0),
                    C(20.0, 21.1046, 19.1046, 22.0, 18.0, 22.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(14.0, 2.0),
                    L(14.0, 7.0),
                    C(14.0, 7.5523, 14.4477, 8.0, 15.0, 8.0),
                    L(20.0, 8.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(10.0, 12.5),
                    L(8.0, 15.0),
                    L(10.0, 17.5),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(14.0, 12.5),
                    L(16.0, 15.0),
                    L(14.0, 17.5),
                ] },
            ],
            BlinkIcon::FileText => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(6.0, 22.0),
                    C(4.8954, 22.0, 4.0, 21.1046, 4.0, 20.0),
                    L(4.0, 4.0),
                    C(4.0, 2.8954, 4.8954, 2.0, 6.0, 2.0),
                    L(14.0, 2.0),
                    C(14.6394, 1.999, 15.2527, 2.2531, 15.704, 2.706),
                    L(19.292, 6.294),
                    C(19.7461, 6.7454, 20.001, 7.3597, 20.0, 8.0),
                    L(20.0, 20.0),
                    C(20.0, 21.1046, 19.1046, 22.0, 18.0, 22.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(14.0, 2.0),
                    L(14.0, 7.0),
                    C(14.0, 7.5523, 14.4477, 8.0, 15.0, 8.0),
                    L(20.0, 8.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(10.0, 9.0),
                    L(8.0, 9.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 13.0),
                    L(8.0, 13.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 17.0),
                    L(8.0, 17.0),
                ] },
            ],
            BlinkIcon::Flashlight => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(18.0, 6.0),
                    C(18.0, 8.0, 16.0, 8.0, 16.0, 10.0),
                    L(16.0, 20.0),
                    C(16.0, 21.1046, 15.1046, 22.0, 14.0, 22.0),
                    L(10.0, 22.0),
                    C(8.8954, 22.0, 8.0, 21.1046, 8.0, 20.0),
                    L(8.0, 10.0),
                    C(8.0, 8.0, 6.0, 8.0, 6.0, 6.0),
                    L(6.0, 2.0),
                    L(18.0, 2.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(6.0, 6.0),
                    L(18.0, 6.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 12.0),
                    L(12.0, 12.0),
                ] },
            ],
            BlinkIcon::FlashlightOff => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 16.0),
                    L(16.0, 20.0),
                    C(16.0, 21.1046, 15.1046, 22.0, 14.0, 22.0),
                    L(10.0, 22.0),
                    C(8.8954, 22.0, 8.0, 21.1046, 8.0, 20.0),
                    L(8.0, 10.0),
                    C(8.0, 8.0, 6.0, 8.0, 6.0, 6.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(7.0, 2.0),
                    L(18.0, 2.0),
                    L(18.0, 6.0),
                    C(18.0, 8.0, 16.0, 8.0, 16.0, 10.0),
                    L(16.0, 11.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(11.0, 6.0),
                    L(18.0, 6.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(2.0, 2.0),
                    L(22.0, 22.0),
                ] },
            ],
            BlinkIcon::Folder => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(20.0, 20.0),
                    C(21.1046, 20.0, 22.0, 19.1046, 22.0, 18.0),
                    L(22.0, 8.0),
                    C(22.0, 6.8954, 21.1046, 6.0, 20.0, 6.0),
                    L(12.1, 6.0),
                    C(11.4203, 6.0067, 10.7838, 5.6677, 10.41, 5.1),
                    L(9.6, 3.9),
                    C(9.2301, 3.3383, 8.6026, 3.0001, 7.93, 3.0),
                    L(4.0, 3.0),
                    C(2.8954, 3.0, 2.0, 3.8954, 2.0, 5.0),
                    L(2.0, 18.0),
                    C(2.0, 19.1046, 2.8954, 20.0, 4.0, 20.0),
                    Z,
                ] },
            ],
            BlinkIcon::FolderOpen => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(6.0, 14.0),
                    L(7.5, 11.1),
                    C(7.8323, 10.4401, 8.5013, 10.0171, 9.24, 10.0),
                    L(20.0, 10.0),
                    C(20.6192, 9.9989, 21.204, 10.2847, 21.5836, 10.7739),
                    C(21.9632, 11.263, 22.0948, 11.9005, 21.94, 12.5),
                    L(20.4, 18.5),
                    C(20.1708, 19.3879, 19.367, 20.0062, 18.45, 20.0),
                    L(4.0, 20.0),
                    C(2.8954, 20.0, 2.0, 19.1046, 2.0, 18.0),
                    L(2.0, 5.0),
                    C(2.0, 3.8954, 2.8954, 3.0, 4.0, 3.0),
                    L(7.9, 3.0),
                    C(8.5797, 2.9933, 9.2162, 3.3323, 9.59, 3.9),
                    L(10.4, 5.1),
                    C(10.7699, 5.6617, 11.3974, 5.9999, 12.07, 6.0),
                    L(18.0, 6.0),
                    C(19.1046, 6.0, 20.0, 6.8954, 20.0, 8.0),
                    L(20.0, 10.0),
                ] },
            ],
            BlinkIcon::Forward => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(15.0, 17.0),
                    L(20.0, 12.0),
                    L(15.0, 7.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(4.0, 18.0),
                    L(4.0, 16.0),
                    C(4.0, 13.7909, 5.7909, 12.0, 8.0, 12.0),
                    L(20.0, 12.0),
                ] },
            ],
            BlinkIcon::Globe => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(22.0, 12.0),
                    C(22.0, 17.5228, 17.5228, 22.0, 12.0, 22.0),
                    C(6.4772, 22.0, 2.0, 17.5228, 2.0, 12.0),
                    C(2.0, 6.4772, 6.4772, 2.0, 12.0, 2.0),
                    C(17.5228, 2.0, 22.0, 6.4772, 22.0, 12.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 2.0),
                    C(6.6667, 7.6, 6.6667, 16.4, 12.0, 22.0),
                    C(17.3333, 16.4, 17.3333, 7.6, 12.0, 2.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(2.0, 12.0),
                    L(22.0, 12.0),
                ] },
            ],
            BlinkIcon::Heart => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(2.0, 9.5),
                    C(2.0, 7.2219, 3.4044, 5.1797, 5.5316, 4.3644),
                    C(7.6588, 3.5491, 10.0684, 4.1295, 11.591, 5.824),
                    C(11.6969, 5.9372, 11.845, 6.0015, 12.0, 6.0015),
                    C(12.155, 6.0015, 12.3031, 5.9372, 12.409, 5.824),
                    C(13.9271, 4.1182, 16.3426, 3.5302, 18.4749, 4.3475),
                    C(20.6071, 5.1647, 22.0109, 7.2165, 22.0, 9.5),
                    C(22.0, 11.79, 20.5, 13.5, 19.0, 15.0),
                    L(13.508, 20.313),
                    C(13.1311, 20.7459, 12.5863, 20.996, 12.0123, 20.9996),
                    C(11.4383, 21.0033, 10.8904, 20.7601, 10.508, 20.332),
                    L(5.0, 15.0),
                    C(3.5, 13.5, 2.0, 11.8, 2.0, 9.5),
                ] },
            ],
            BlinkIcon::Image => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(5.0, 3.0),
                    L(19.0, 3.0),
                    C(20.1046, 3.0, 21.0, 3.8954, 21.0, 5.0),
                    L(21.0, 19.0),
                    C(21.0, 20.1046, 20.1046, 21.0, 19.0, 21.0),
                    L(5.0, 21.0),
                    C(3.8954, 21.0, 3.0, 20.1046, 3.0, 19.0),
                    L(3.0, 5.0),
                    C(3.0, 3.8954, 3.8954, 3.0, 5.0, 3.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(11.0, 9.0),
                    C(11.0, 10.1046, 10.1046, 11.0, 9.0, 11.0),
                    C(7.8954, 11.0, 7.0, 10.1046, 7.0, 9.0),
                    C(7.0, 7.8954, 7.8954, 7.0, 9.0, 7.0),
                    C(10.1046, 7.0, 11.0, 7.8954, 11.0, 9.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(21.0, 15.0),
                    L(17.914, 11.914),
                    C(17.133, 11.1332, 15.867, 11.1332, 15.086, 11.914),
                    L(6.0, 21.0),
                ] },
            ],
            BlinkIcon::KeyRound => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(2.586, 17.414),
                    C(2.2109, 17.789, 2.0001, 18.2976, 2.0, 18.828),
                    L(2.0, 21.0),
                    C(2.0, 21.5523, 2.4477, 22.0, 3.0, 22.0),
                    L(6.0, 22.0),
                    C(6.5523, 22.0, 7.0, 21.5523, 7.0, 21.0),
                    L(7.0, 20.0),
                    C(7.0, 19.4477, 7.4477, 19.0, 8.0, 19.0),
                    L(9.0, 19.0),
                    C(9.5523, 19.0, 10.0, 18.5523, 10.0, 18.0),
                    L(10.0, 17.0),
                    C(10.0, 16.4477, 10.4477, 16.0, 11.0, 16.0),
                    L(11.172, 16.0),
                    C(11.7024, 15.9999, 12.211, 15.7891, 12.586, 15.414),
                    L(13.4, 14.6),
                    C(16.2622, 15.597, 19.4336, 14.4836, 21.0444, 11.9161),
                    C(22.6551, 9.3487, 22.2776, 6.0087, 20.1344, 3.8656),
                    C(17.9913, 1.7224, 14.6513, 1.3449, 12.0839, 2.9556),
                    C(9.5164, 4.5664, 8.403, 7.7378, 9.4, 10.6),
                    Z,
                ] },
                Shape { fill: true, stroke: true, stroke_width: 2.0, ops: &[
                    M(17.0, 7.5),
                    C(17.0, 7.7761, 16.7761, 8.0, 16.5, 8.0),
                    C(16.2239, 8.0, 16.0, 7.7761, 16.0, 7.5),
                    C(16.0, 7.2239, 16.2239, 7.0, 16.5, 7.0),
                    C(16.7761, 7.0, 17.0, 7.2239, 17.0, 7.5),
                    Z,
                ] },
            ],
            BlinkIcon::Laptop => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(18.0, 5.0),
                    C(19.1046, 5.0, 20.0, 5.8954, 20.0, 7.0),
                    L(20.0, 15.526),
                    C(19.9999, 15.8374, 20.0725, 16.1446, 20.212, 16.423),
                    L(21.28, 18.55),
                    C(21.4368, 18.8611, 21.4203, 19.2314, 21.2366, 19.5274),
                    C(21.0529, 19.8234, 20.7284, 20.0024, 20.38, 20.0),
                    L(3.62, 20.0),
                    C(3.2716, 20.0024, 2.9471, 19.8234, 2.7634, 19.5274),
                    C(2.5797, 19.2314, 2.5632, 18.8611, 2.72, 18.55),
                    L(3.788, 16.423),
                    C(3.9275, 16.1446, 4.0001, 15.8374, 4.0, 15.526),
                    L(4.0, 7.0),
                    C(4.0, 5.8954, 4.8954, 5.0, 6.0, 5.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(20.054, 15.987),
                    L(3.946, 15.987),
                ] },
            ],
            BlinkIcon::LayoutGrid => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(4.0, 3.0),
                    L(9.0, 3.0),
                    C(9.5523, 3.0, 10.0, 3.4477, 10.0, 4.0),
                    L(10.0, 9.0),
                    C(10.0, 9.5523, 9.5523, 10.0, 9.0, 10.0),
                    L(4.0, 10.0),
                    C(3.4477, 10.0, 3.0, 9.5523, 3.0, 9.0),
                    L(3.0, 4.0),
                    C(3.0, 3.4477, 3.4477, 3.0, 4.0, 3.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(15.0, 3.0),
                    L(20.0, 3.0),
                    C(20.5523, 3.0, 21.0, 3.4477, 21.0, 4.0),
                    L(21.0, 9.0),
                    C(21.0, 9.5523, 20.5523, 10.0, 20.0, 10.0),
                    L(15.0, 10.0),
                    C(14.4477, 10.0, 14.0, 9.5523, 14.0, 9.0),
                    L(14.0, 4.0),
                    C(14.0, 3.4477, 14.4477, 3.0, 15.0, 3.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(15.0, 14.0),
                    L(20.0, 14.0),
                    C(20.5523, 14.0, 21.0, 14.4477, 21.0, 15.0),
                    L(21.0, 20.0),
                    C(21.0, 20.5523, 20.5523, 21.0, 20.0, 21.0),
                    L(15.0, 21.0),
                    C(14.4477, 21.0, 14.0, 20.5523, 14.0, 20.0),
                    L(14.0, 15.0),
                    C(14.0, 14.4477, 14.4477, 14.0, 15.0, 14.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(4.0, 14.0),
                    L(9.0, 14.0),
                    C(9.5523, 14.0, 10.0, 14.4477, 10.0, 15.0),
                    L(10.0, 20.0),
                    C(10.0, 20.5523, 9.5523, 21.0, 9.0, 21.0),
                    L(4.0, 21.0),
                    C(3.4477, 21.0, 3.0, 20.5523, 3.0, 20.0),
                    L(3.0, 15.0),
                    C(3.0, 14.4477, 3.4477, 14.0, 4.0, 14.0),
                    Z,
                ] },
            ],
            BlinkIcon::Link => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(11.0, 6.0),
                    L(12.5, 4.5),
                    C(13.9359, 3.1558, 16.0265, 2.7784, 17.8418, 3.5356),
                    C(19.6571, 4.2928, 20.8598, 6.0439, 20.915, 8.01),
                    C(20.9162, 9.3133, 20.4085, 10.5655, 19.5, 11.5),
                    L(18.0, 13.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(13.0, 18.0),
                    L(11.5, 19.5),
                    C(10.0641, 20.8442, 7.9735, 21.2216, 6.1582, 20.4644),
                    C(4.3429, 19.7072, 3.1402, 17.9561, 3.085, 15.99),
                    C(3.0838, 14.6867, 3.5915, 13.4345, 4.5, 12.5),
                    L(6.0, 11.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(9.0, 15.0),
                    L(15.0, 9.0),
                ] },
            ],
            BlinkIcon::LoaderCircle => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(21.0, 12.0),
                    C(20.9998, 15.899, 18.4891, 19.3544, 14.7809, 20.5592),
                    C(11.0727, 21.7639, 7.0105, 20.4439, 4.7188, 17.2895),
                    C(2.4271, 14.1351, 2.4271, 9.8638, 4.7188, 6.7095),
                    C(7.0106, 3.5552, 11.0728, 2.2352, 14.781, 3.44),
                ] },
            ],
            BlinkIcon::Lock => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(5.0, 11.0),
                    L(19.0, 11.0),
                    C(20.1046, 11.0, 21.0, 11.8954, 21.0, 13.0),
                    L(21.0, 20.0),
                    C(21.0, 21.1046, 20.1046, 22.0, 19.0, 22.0),
                    L(5.0, 22.0),
                    C(3.8954, 22.0, 3.0, 21.1046, 3.0, 20.0),
                    L(3.0, 13.0),
                    C(3.0, 11.8954, 3.8954, 11.0, 5.0, 11.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(7.0, 11.0),
                    L(7.0, 7.0),
                    C(7.0, 4.2386, 9.2386, 2.0, 12.0, 2.0),
                    C(14.7614, 2.0, 17.0, 4.2386, 17.0, 7.0),
                    L(17.0, 11.0),
                ] },
            ],
            BlinkIcon::MessageSquare => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(22.0, 17.0),
                    C(22.0, 18.1046, 21.1046, 19.0, 20.0, 19.0),
                    L(6.828, 19.0),
                    C(6.2976, 19.0001, 5.789, 19.2109, 5.414, 19.586),
                    L(3.212, 21.788),
                    C(3.0089, 21.991, 2.7036, 22.0517, 2.4383, 21.9419),
                    C(2.173, 21.832, 2.0, 21.5731, 2.0, 21.286),
                    L(2.0, 5.0),
                    C(2.0, 3.8954, 2.8954, 3.0, 4.0, 3.0),
                    L(20.0, 3.0),
                    C(21.1046, 3.0, 22.0, 3.8954, 22.0, 5.0),
                    Z,
                ] },
            ],
            BlinkIcon::Minus => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(5.0, 12.0),
                    L(19.0, 12.0),
                ] },
            ],
            BlinkIcon::Monitor => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(4.0, 3.0),
                    L(20.0, 3.0),
                    C(21.1046, 3.0, 22.0, 3.8954, 22.0, 5.0),
                    L(22.0, 15.0),
                    C(22.0, 16.1046, 21.1046, 17.0, 20.0, 17.0),
                    L(4.0, 17.0),
                    C(2.8954, 17.0, 2.0, 16.1046, 2.0, 15.0),
                    L(2.0, 5.0),
                    C(2.0, 3.8954, 2.8954, 3.0, 4.0, 3.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(8.0, 21.0),
                    L(16.0, 21.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 17.0),
                    L(12.0, 21.0),
                ] },
            ],
            BlinkIcon::MonitorSmartphone => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(10.0, 14.0),
                    L(10.0, 18.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(18.0, 5.0),
                    C(18.0, 3.8954, 17.1046, 3.0, 16.0, 3.0),
                    L(4.0, 3.0),
                    C(2.8954, 3.0, 2.0, 3.8954, 2.0, 5.0),
                    L(2.0, 12.0),
                    C(2.0, 13.1046, 2.8954, 14.0, 4.0, 14.0),
                    L(11.0, 14.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(7.0, 18.0),
                    L(11.0, 18.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(17.0, 9.0),
                    L(20.0, 9.0),
                    C(21.1046, 9.0, 22.0, 9.8954, 22.0, 11.0),
                    L(22.0, 19.0),
                    C(22.0, 20.1046, 21.1046, 21.0, 20.0, 21.0),
                    L(17.0, 21.0),
                    C(15.8954, 21.0, 15.0, 20.1046, 15.0, 19.0),
                    L(15.0, 11.0),
                    C(15.0, 9.8954, 15.8954, 9.0, 17.0, 9.0),
                    Z,
                ] },
            ],
            BlinkIcon::Moon => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(20.985, 12.486),
                    C(20.7239, 17.3235, 16.6804, 21.0863, 11.8366, 20.9994),
                    C(6.9929, 20.9125, 3.087, 17.007, 2.9996, 12.1633),
                    C(2.9121, 7.3195, 6.6745, 3.2757, 11.512, 3.014),
                    C(11.917, 2.992, 12.129, 3.474, 11.914, 3.817),
                    C(10.4332, 6.1863, 10.7837, 9.2641, 12.7593, 11.2397),
                    C(14.7349, 13.2153, 17.8127, 13.5658, 20.182, 12.085),
                    C(20.526, 11.87, 21.007, 12.081, 20.985, 12.486),
                ] },
            ],
            BlinkIcon::PanelRight => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(5.0, 3.0),
                    L(19.0, 3.0),
                    C(20.1046, 3.0, 21.0, 3.8954, 21.0, 5.0),
                    L(21.0, 19.0),
                    C(21.0, 20.1046, 20.1046, 21.0, 19.0, 21.0),
                    L(5.0, 21.0),
                    C(3.8954, 21.0, 3.0, 20.1046, 3.0, 19.0),
                    L(3.0, 5.0),
                    C(3.0, 3.8954, 3.8954, 3.0, 5.0, 3.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(15.0, 3.0),
                    L(15.0, 21.0),
                ] },
            ],
            BlinkIcon::Paperclip => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 6.0),
                    L(7.586, 14.586),
                    C(6.8048, 15.3672, 6.8048, 16.6338, 7.586, 17.415),
                    C(8.3672, 18.1962, 9.6338, 18.1962, 10.415, 17.415),
                    L(18.829, 8.829),
                    C(20.3911, 7.2669, 20.3911, 4.7341, 18.829, 3.172),
                    C(17.2669, 1.6099, 14.7341, 1.6099, 13.172, 3.172),
                    L(4.793, 11.723),
                    C(3.2567, 13.2345, 2.649, 15.4539, 3.2012, 17.5372),
                    C(3.7534, 19.6205, 5.3805, 21.2476, 7.4638, 21.7998),
                    C(9.5471, 22.352, 11.7665, 21.7443, 13.278, 20.208),
                    L(21.657, 11.657),
                ] },
            ],
            BlinkIcon::Pin => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 17.0),
                    L(12.0, 22.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(9.0, 10.76),
                    C(8.9996, 11.5189, 8.5697, 12.2123, 7.89, 12.55),
                    L(6.11, 13.45),
                    C(5.4303, 13.7877, 5.0004, 14.4811, 5.0, 15.24),
                    L(5.0, 16.0),
                    C(5.0, 16.5523, 5.4477, 17.0, 6.0, 17.0),
                    L(18.0, 17.0),
                    C(18.5523, 17.0, 19.0, 16.5523, 19.0, 16.0),
                    L(19.0, 15.24),
                    C(18.9996, 14.4811, 18.5697, 13.7877, 17.89, 13.45),
                    L(16.11, 12.55),
                    C(15.4303, 12.2123, 15.0004, 11.5189, 15.0, 10.76),
                    L(15.0, 7.0),
                    C(15.0, 6.4477, 15.4477, 6.0, 16.0, 6.0),
                    C(17.1046, 6.0, 18.0, 5.1046, 18.0, 4.0),
                    C(18.0, 2.8954, 17.1046, 2.0, 16.0, 2.0),
                    L(8.0, 2.0),
                    C(6.8954, 2.0, 6.0, 2.8954, 6.0, 4.0),
                    C(6.0, 5.1046, 6.8954, 6.0, 8.0, 6.0),
                    C(8.5523, 6.0, 9.0, 6.4477, 9.0, 7.0),
                    Z,
                ] },
            ],
            BlinkIcon::Plus => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(5.0, 12.0),
                    L(19.0, 12.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 5.0),
                    L(12.0, 19.0),
                ] },
            ],
            BlinkIcon::RefreshCw => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(3.0, 12.0),
                    C(3.0, 7.0294, 7.0294, 3.0, 12.0, 3.0),
                    C(14.516, 3.0095, 16.931, 3.9912, 18.74, 5.74),
                    L(21.0, 8.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(21.0, 3.0),
                    L(21.0, 8.0),
                    L(16.0, 8.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(21.0, 12.0),
                    C(21.0, 16.9706, 16.9706, 21.0, 12.0, 21.0),
                    C(9.484, 20.9905, 7.069, 20.0088, 5.26, 18.26),
                    L(3.0, 16.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(8.0, 16.0),
                    L(3.0, 16.0),
                    L(3.0, 21.0),
                ] },
            ],
            BlinkIcon::Reply => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(20.0, 18.0),
                    L(20.0, 16.0),
                    C(20.0, 13.7909, 18.2091, 12.0, 16.0, 12.0),
                    L(4.0, 12.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(9.0, 17.0),
                    L(4.0, 12.0),
                    L(9.0, 7.0),
                ] },
            ],
            BlinkIcon::ScanQrCode => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(17.0, 12.0),
                    L(17.0, 16.0),
                    C(17.0, 16.5523, 16.5523, 17.0, 16.0, 17.0),
                    L(12.0, 17.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(17.0, 3.0),
                    L(19.0, 3.0),
                    C(20.1046, 3.0, 21.0, 3.8954, 21.0, 5.0),
                    L(21.0, 7.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(17.0, 8.0),
                    L(17.0, 7.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(21.0, 17.0),
                    L(21.0, 19.0),
                    C(21.0, 20.1046, 20.1046, 21.0, 19.0, 21.0),
                    L(17.0, 21.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(3.0, 7.0),
                    L(3.0, 5.0),
                    C(3.0, 3.8954, 3.8954, 3.0, 5.0, 3.0),
                    L(7.0, 3.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(7.0, 17.0),
                    L(7.01, 17.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(7.0, 21.0),
                    L(5.0, 21.0),
                    C(3.8954, 21.0, 3.0, 20.1046, 3.0, 19.0),
                    L(3.0, 17.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(8.0, 7.0),
                    L(11.0, 7.0),
                    C(11.5523, 7.0, 12.0, 7.4477, 12.0, 8.0),
                    L(12.0, 11.0),
                    C(12.0, 11.5523, 11.5523, 12.0, 11.0, 12.0),
                    L(8.0, 12.0),
                    C(7.4477, 12.0, 7.0, 11.5523, 7.0, 11.0),
                    L(7.0, 8.0),
                    C(7.0, 7.4477, 7.4477, 7.0, 8.0, 7.0),
                    Z,
                ] },
            ],
            BlinkIcon::Search => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(21.0, 21.0),
                    L(16.66, 16.66),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(19.0, 11.0),
                    C(19.0, 15.4183, 15.4183, 19.0, 11.0, 19.0),
                    C(6.5817, 19.0, 3.0, 15.4183, 3.0, 11.0),
                    C(3.0, 6.5817, 6.5817, 3.0, 11.0, 3.0),
                    C(15.4183, 3.0, 19.0, 6.5817, 19.0, 11.0),
                    Z,
                ] },
            ],
            BlinkIcon::Settings => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(9.671, 4.136),
                    C(9.7852, 2.9348, 10.7939, 2.0174, 12.0005, 2.0174),
                    C(13.2071, 2.0174, 14.2158, 2.9348, 14.33, 4.136),
                    C(14.3972, 4.8959, 14.8307, 5.5754, 15.4915, 5.9567),
                    C(16.1523, 6.3379, 16.9574, 6.3731, 17.649, 6.051),
                    C(18.7452, 5.5533, 20.0402, 5.9686, 20.6425, 7.0111),
                    C(21.2448, 8.0536, 20.9577, 9.3829, 19.979, 10.084),
                    C(19.3547, 10.5221, 18.983, 11.2369, 18.983, 11.9995),
                    C(18.983, 12.7621, 19.3547, 13.477, 19.979, 13.915),
                    C(20.9577, 14.6161, 21.2448, 15.9454, 20.6425, 16.9879),
                    C(20.0402, 18.0304, 18.7452, 18.4457, 17.649, 17.948),
                    C(16.9574, 17.6259, 16.1523, 17.6611, 15.4915, 18.0423),
                    C(14.8307, 18.4236, 14.3972, 19.1031, 14.33, 19.863),
                    C(14.2158, 21.0642, 13.2071, 21.9816, 12.0005, 21.9816),
                    C(10.7939, 21.9816, 9.7852, 21.0642, 9.671, 19.863),
                    C(9.6039, 19.1028, 9.1703, 18.423, 8.5092, 18.0417),
                    C(7.8482, 17.6604, 7.0427, 17.6254, 6.351, 17.948),
                    C(5.2548, 18.4457, 3.9598, 18.0304, 3.3575, 16.9879),
                    C(2.7552, 15.9454, 3.0423, 14.6161, 4.021, 13.915),
                    C(4.6453, 13.477, 5.017, 12.7621, 5.017, 11.9995),
                    C(5.017, 11.2369, 4.6453, 10.5221, 4.021, 10.084),
                    C(3.0437, 9.3826, 2.7574, 8.0544, 3.359, 7.0127),
                    C(3.9606, 5.971, 5.254, 5.5551, 6.35, 6.051),
                    C(7.0416, 6.3731, 7.8467, 6.3379, 8.5075, 5.9567),
                    C(9.1683, 5.5754, 9.6018, 4.8959, 9.669, 4.136),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(15.0, 12.0),
                    C(15.0, 13.6569, 13.6569, 15.0, 12.0, 15.0),
                    C(10.3431, 15.0, 9.0, 13.6569, 9.0, 12.0),
                    C(9.0, 10.3431, 10.3431, 9.0, 12.0, 9.0),
                    C(13.6569, 9.0, 15.0, 10.3431, 15.0, 12.0),
                    Z,
                ] },
            ],
            BlinkIcon::Share2 => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(21.0, 5.0),
                    C(21.0, 6.6569, 19.6569, 8.0, 18.0, 8.0),
                    C(16.3431, 8.0, 15.0, 6.6569, 15.0, 5.0),
                    C(15.0, 3.3431, 16.3431, 2.0, 18.0, 2.0),
                    C(19.6569, 2.0, 21.0, 3.3431, 21.0, 5.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(9.0, 12.0),
                    C(9.0, 13.6569, 7.6569, 15.0, 6.0, 15.0),
                    C(4.3431, 15.0, 3.0, 13.6569, 3.0, 12.0),
                    C(3.0, 10.3431, 4.3431, 9.0, 6.0, 9.0),
                    C(7.6569, 9.0, 9.0, 10.3431, 9.0, 12.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(21.0, 19.0),
                    C(21.0, 20.6569, 19.6569, 22.0, 18.0, 22.0),
                    C(16.3431, 22.0, 15.0, 20.6569, 15.0, 19.0),
                    C(15.0, 17.3431, 16.3431, 16.0, 18.0, 16.0),
                    C(19.6569, 16.0, 21.0, 17.3431, 21.0, 19.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(8.59, 13.51),
                    L(15.42, 17.49),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(15.41, 6.51),
                    L(8.59, 10.49),
                ] },
            ],
            BlinkIcon::Shield => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(20.0, 13.0),
                    C(20.0, 18.0, 16.5, 20.5, 12.34, 21.95),
                    C(12.1222, 22.0238, 11.8855, 22.0203, 11.67, 21.94),
                    C(7.5, 20.5, 4.0, 18.0, 4.0, 13.0),
                    L(4.0, 6.0),
                    C(4.0, 5.4477, 4.4477, 5.0, 5.0, 5.0),
                    C(7.0, 5.0, 9.5, 3.8, 11.24, 2.28),
                    C(11.6777, 1.9061, 12.3223, 1.9061, 12.76, 2.28),
                    C(14.51, 3.81, 17.0, 5.0, 19.0, 5.0),
                    C(19.5523, 5.0, 20.0, 5.4477, 20.0, 6.0),
                    Z,
                ] },
            ],
            BlinkIcon::ShieldCheck => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(20.0, 13.0),
                    C(20.0, 18.0, 16.5, 20.5, 12.34, 21.95),
                    C(12.1222, 22.0238, 11.8855, 22.0203, 11.67, 21.94),
                    C(7.5, 20.5, 4.0, 18.0, 4.0, 13.0),
                    L(4.0, 6.0),
                    C(4.0, 5.4477, 4.4477, 5.0, 5.0, 5.0),
                    C(7.0, 5.0, 9.5, 3.8, 11.24, 2.28),
                    C(11.6777, 1.9061, 12.3223, 1.9061, 12.76, 2.28),
                    C(14.51, 3.81, 17.0, 5.0, 19.0, 5.0),
                    C(19.5523, 5.0, 20.0, 5.4477, 20.0, 6.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(9.0, 12.0),
                    L(11.0, 14.0),
                    L(15.0, 10.0),
                ] },
            ],
            BlinkIcon::Smartphone => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(8.0, 2.0),
                    L(16.0, 2.0),
                    C(17.1046, 2.0, 18.0, 2.8954, 18.0, 4.0),
                    L(18.0, 20.0),
                    C(18.0, 21.1046, 17.1046, 22.0, 16.0, 22.0),
                    L(8.0, 22.0),
                    C(6.8954, 22.0, 6.0, 21.1046, 6.0, 20.0),
                    L(6.0, 4.0),
                    C(6.0, 2.8954, 6.8954, 2.0, 8.0, 2.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 18.0),
                    L(12.01, 18.0),
                ] },
            ],
            BlinkIcon::Square => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(5.0, 3.0),
                    L(19.0, 3.0),
                    C(20.1046, 3.0, 21.0, 3.8954, 21.0, 5.0),
                    L(21.0, 19.0),
                    C(21.0, 20.1046, 20.1046, 21.0, 19.0, 21.0),
                    L(5.0, 21.0),
                    C(3.8954, 21.0, 3.0, 20.1046, 3.0, 19.0),
                    L(3.0, 5.0),
                    C(3.0, 3.8954, 3.8954, 3.0, 5.0, 3.0),
                    Z,
                ] },
            ],
            BlinkIcon::SquareCheck => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(5.0, 3.0),
                    L(19.0, 3.0),
                    C(20.1046, 3.0, 21.0, 3.8954, 21.0, 5.0),
                    L(21.0, 19.0),
                    C(21.0, 20.1046, 20.1046, 21.0, 19.0, 21.0),
                    L(5.0, 21.0),
                    C(3.8954, 21.0, 3.0, 20.1046, 3.0, 19.0),
                    L(3.0, 5.0),
                    C(3.0, 3.8954, 3.8954, 3.0, 5.0, 3.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 9.0),
                    L(10.5, 14.5),
                    L(8.0, 12.0),
                ] },
            ],
            BlinkIcon::SquarePen => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 3.0),
                    L(5.0, 3.0),
                    C(3.8954, 3.0, 3.0, 3.8954, 3.0, 5.0),
                    L(3.0, 19.0),
                    C(3.0, 20.1046, 3.8954, 21.0, 5.0, 21.0),
                    L(19.0, 21.0),
                    C(20.1046, 21.0, 21.0, 20.1046, 21.0, 19.0),
                    L(21.0, 12.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(18.375, 2.625),
                    C(19.2034, 1.7966, 20.5466, 1.7966, 21.375, 2.625),
                    C(22.2034, 3.4534, 22.2034, 4.7966, 21.375, 5.625),
                    L(12.362, 14.639),
                    C(12.1245, 14.8762, 11.8312, 15.0499, 11.509, 15.144),
                    L(8.636, 15.984),
                    C(8.4607, 16.0351, 8.2715, 15.9866, 8.1424, 15.8576),
                    C(8.0134, 15.7285, 7.9649, 15.5393, 8.016, 15.364),
                    L(8.856, 12.491),
                    C(8.9505, 12.1691, 9.1245, 11.8761, 9.362, 11.639),
                    Z,
                ] },
            ],
            BlinkIcon::Sun => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 12.0),
                    C(16.0, 14.2091, 14.2091, 16.0, 12.0, 16.0),
                    C(9.7909, 16.0, 8.0, 14.2091, 8.0, 12.0),
                    C(8.0, 9.7909, 9.7909, 8.0, 12.0, 8.0),
                    C(14.2091, 8.0, 16.0, 9.7909, 16.0, 12.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 2.0),
                    L(12.0, 4.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 20.0),
                    L(12.0, 22.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(4.93, 4.93),
                    L(6.34, 6.34),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(17.66, 17.66),
                    L(19.07, 19.07),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(2.0, 12.0),
                    L(4.0, 12.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(20.0, 12.0),
                    L(22.0, 12.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(6.34, 17.66),
                    L(4.93, 19.07),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(19.07, 4.93),
                    L(17.66, 6.34),
                ] },
            ],
            BlinkIcon::SunMoon => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 2.0),
                    L(12.0, 4.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(14.837, 16.385),
                    C(14.1553, 19.2609, 11.4807, 21.2119, 8.534, 20.983),
                    C(5.5873, 20.754, 3.2463, 18.4133, 3.0169, 15.4666),
                    C(2.7875, 12.5199, 4.7382, 9.8451, 7.614, 9.163),
                    C(8.238, 9.016, 8.584, 9.823, 8.329, 10.411),
                    C(7.6776, 11.9168, 8.0119, 13.6677, 9.1721, 14.8277),
                    C(10.3323, 15.9878, 12.0833, 16.3217, 13.589, 15.67),
                    C(14.178, 15.415, 14.985, 15.76, 14.837, 16.385),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 12.0),
                    C(16.0, 9.7909, 14.2091, 8.0, 12.0, 8.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(19.0, 5.0),
                    L(17.744, 6.256),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(20.0, 12.0),
                    L(22.0, 12.0),
                ] },
            ],
            BlinkIcon::TextSelect => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(14.0, 21.0),
                    L(15.0, 21.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(14.0, 3.0),
                    L(15.0, 3.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(19.0, 3.0),
                    C(20.1046, 3.0, 21.0, 3.8954, 21.0, 5.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(21.0, 14.0),
                    L(21.0, 15.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(21.0, 19.0),
                    C(21.0, 20.1046, 20.1046, 21.0, 19.0, 21.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(21.0, 9.0),
                    L(21.0, 10.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(3.0, 14.0),
                    L(3.0, 15.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(3.0, 9.0),
                    L(3.0, 10.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(5.0, 21.0),
                    C(3.8954, 21.0, 3.0, 20.1046, 3.0, 19.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(5.0, 3.0),
                    C(3.8954, 3.0, 3.0, 3.8954, 3.0, 5.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(7.0, 12.0),
                    L(17.0, 12.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(7.0, 16.0),
                    L(13.0, 16.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(7.0, 8.0),
                    L(15.0, 8.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(9.0, 21.0),
                    L(10.0, 21.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(9.0, 3.0),
                    L(10.0, 3.0),
                ] },
            ],
            BlinkIcon::Trash2 => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(10.0, 11.0),
                    L(10.0, 17.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(14.0, 11.0),
                    L(14.0, 17.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(19.0, 6.0),
                    L(19.0, 20.0),
                    C(19.0, 21.1046, 18.1046, 22.0, 17.0, 22.0),
                    L(7.0, 22.0),
                    C(5.8954, 22.0, 5.0, 21.1046, 5.0, 20.0),
                    L(5.0, 6.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(3.0, 6.0),
                    L(21.0, 6.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(8.0, 6.0),
                    L(8.0, 4.0),
                    C(8.0, 2.8954, 8.8954, 2.0, 10.0, 2.0),
                    L(14.0, 2.0),
                    C(15.1046, 2.0, 16.0, 2.8954, 16.0, 4.0),
                    L(16.0, 6.0),
                ] },
            ],
            BlinkIcon::User => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(19.0, 21.0),
                    L(19.0, 19.0),
                    C(19.0, 16.7909, 17.2091, 15.0, 15.0, 15.0),
                    L(9.0, 15.0),
                    C(6.7909, 15.0, 5.0, 16.7909, 5.0, 19.0),
                    L(5.0, 21.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 7.0),
                    C(16.0, 9.2091, 14.2091, 11.0, 12.0, 11.0),
                    C(9.7909, 11.0, 8.0, 9.2091, 8.0, 7.0),
                    C(8.0, 4.7909, 9.7909, 3.0, 12.0, 3.0),
                    C(14.2091, 3.0, 16.0, 4.7909, 16.0, 7.0),
                    Z,
                ] },
            ],
            BlinkIcon::UserPlus => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 21.0),
                    L(16.0, 19.0),
                    C(16.0, 16.7909, 14.2091, 15.0, 12.0, 15.0),
                    L(6.0, 15.0),
                    C(3.7909, 15.0, 2.0, 16.7909, 2.0, 19.0),
                    L(2.0, 21.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(13.0, 7.0),
                    C(13.0, 9.2091, 11.2091, 11.0, 9.0, 11.0),
                    C(6.7909, 11.0, 5.0, 9.2091, 5.0, 7.0),
                    C(5.0, 4.7909, 6.7909, 3.0, 9.0, 3.0),
                    C(11.2091, 3.0, 13.0, 4.7909, 13.0, 7.0),
                    Z,
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(19.0, 8.0),
                    L(19.0, 14.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(22.0, 11.0),
                    L(16.0, 11.0),
                ] },
            ],
            BlinkIcon::Users => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 21.0),
                    L(16.0, 19.0),
                    C(16.0, 16.7909, 14.2091, 15.0, 12.0, 15.0),
                    L(6.0, 15.0),
                    C(3.7909, 15.0, 2.0, 16.7909, 2.0, 19.0),
                    L(2.0, 21.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(16.0, 3.128),
                    C(17.7642, 3.5854, 18.9962, 5.1775, 18.9962, 7.0),
                    C(18.9962, 8.8225, 17.7642, 10.4146, 16.0, 10.872),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(22.0, 21.0),
                    L(22.0, 19.0),
                    C(21.9986, 17.1771, 20.765, 15.5857, 19.0, 15.13),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(13.0, 7.0),
                    C(13.0, 9.2091, 11.2091, 11.0, 9.0, 11.0),
                    C(6.7909, 11.0, 5.0, 9.2091, 5.0, 7.0),
                    C(5.0, 4.7909, 6.7909, 3.0, 9.0, 3.0),
                    C(11.2091, 3.0, 13.0, 4.7909, 13.0, 7.0),
                    Z,
                ] },
            ],
            BlinkIcon::Wifi => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(12.0, 20.0),
                    L(12.01, 20.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(2.0, 8.82),
                    C(7.694, 3.7271, 16.306, 3.7271, 22.0, 8.82),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(5.0, 12.859),
                    C(8.8884, 9.0476, 15.1116, 9.0476, 19.0, 12.859),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(8.5, 16.429),
                    C(10.4442, 14.5233, 13.5558, 14.5233, 15.5, 16.429),
                ] },
            ],
            BlinkIcon::X => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(18.0, 6.0),
                    L(6.0, 18.0),
                ] },
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(6.0, 6.0),
                    L(18.0, 18.0),
                ] },
            ],
            BlinkIcon::Zap => &[
                Shape { fill: false, stroke: true, stroke_width: 2.0, ops: &[
                    M(4.0, 14.0),
                    C(3.6137, 14.0013, 3.2613, 13.7801, 3.0945, 13.4317),
                    C(2.9278, 13.0832, 2.9767, 12.67, 3.22, 12.37),
                    L(13.12, 2.17),
                    C(13.273, 1.9935, 13.5278, 1.9463, 13.7337, 2.0565),
                    C(13.9397, 2.1667, 14.042, 2.4048, 13.98, 2.63),
                    L(12.06, 8.65),
                    C(11.9451, 8.9576, 11.9885, 9.302, 12.1761, 9.5714),
                    C(12.3637, 9.8409, 12.6717, 10.0011, 13.0, 10.0),
                    L(20.0, 10.0),
                    C(20.3863, 9.9987, 20.7387, 10.2199, 20.9055, 10.5683),
                    C(21.0722, 10.9168, 21.0233, 11.33, 20.78, 11.63),
                    L(10.88, 21.83),
                    C(10.7271, 22.0065, 10.4722, 22.0537, 10.2663, 21.9435),
                    C(10.0603, 21.8333, 9.9581, 21.5952, 10.02, 21.37),
                    L(11.94, 15.35),
                    C(12.0549, 15.0424, 12.0115, 14.698, 11.8239, 14.4286),
                    C(11.6363, 14.1591, 11.3283, 13.9989, 11.0, 14.0),
                    Z,
                ] },
            ],
        }
    }

    pub(crate) fn paint(self, p: &mut Painter<'_>, size: f32, color: Color) {
        let scale = size / VIEWBOX;
        for shape in self.shapes() {
            let mut path = Path::new();
            for &op in shape.ops {
                match op {
                    Op::M(x, y) => { path.move_to(x * scale, y * scale); }
                    Op::L(x, y) => { path.line_to(x * scale, y * scale); }
                    Op::Q(cx, cy, x, y) => { path.quad_to(cx * scale, cy * scale, x * scale, y * scale); }
                    Op::C(c1x, c1y, c2x, c2y, x, y) => { path.cubic_to(c1x * scale, c1y * scale, c2x * scale, c2y * scale, x * scale, y * scale); }
                    Op::Z => { path.close(); }
                }
            }
            if shape.fill {
                p.fill_path(&path, FillRule::NonZero, color);
            }
            if shape.stroke {
                let width = (shape.stroke_width * scale).max(1.15);
                p.stroke_path(&path, StrokeStyle::new(width).cap(LineCap::Round).join(LineJoin::Round), color);
            }
        }
    }
}

/// Draws a crisp standalone vector Lucide icon at the requested logical size.
pub(crate) fn draw(ui: &mut Ui<'_>, icon: BlinkIcon, size: f32, color: Color) {
    ui.canvas(size, size).pointer_events_none().paint(move |p| {
        icon.paint(p, size, color);
    });
}

/// Draws a standalone vector Lucide icon at the theme's default icon size (`font_size + 2`).
pub(crate) fn show(ui: &mut Ui<'_>, icon: BlinkIcon, color: Color) {
    let size = ui.theme().font_size + 2.0;
    draw(ui, icon, size, color);
}

fn atlas_alpha() -> &'static [u8] {
    static ALPHA: OnceLock<Vec<u8>> = OnceLock::new();
    ALPHA.get_or_init(|| {
        let img = image::load_from_memory_with_format(ATLAS_PNG, image::ImageFormat::Png)
            .expect("bundled Lucide icon atlas is valid PNG")
            .to_rgba8();
        debug_assert_eq!(img.width(), TILE_SIZE);
        debug_assert_eq!(img.height(), TILE_SIZE * BlinkIcon::ALL.len() as u32);
        img.pixels().map(|px| px.0[3]).collect()
    })
}

fn to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Returns a cached tinted 64×64 straight-RGBA bitmap for `cpui` widget `.icon(&bmp)` slots.
pub(crate) fn bmp(icon: BlinkIcon, color: Color) -> Bitmap {
    let r = to_u8(color.r);
    let g = to_u8(color.g);
    let b = to_u8(color.b);
    let a = to_u8(color.a);
    let key = (icon as u16, u32::from_be_bytes([r, g, b, a]));
    thread_local! {
        static CACHE: RefCell<HashMap<(u16, u32), Bitmap>> = RefCell::new(HashMap::new());
    }
    CACHE.with(|cache| {
        if let Some(existing) = cache.borrow().get(&key) {
            return existing.clone();
        }
        let start = (icon as usize) * TILE_PIXELS;
        let alphas = &atlas_alpha()[start..start + TILE_PIXELS];
        let mut rgba = Vec::with_capacity(TILE_PIXELS * 4);
        for &px_a in alphas {
            let out_a = ((u16::from(px_a) * u16::from(a) + 127) / 255) as u8;
            rgba.extend_from_slice(&[r, g, b, out_a]);
        }
        let bitmap = Bitmap::from_rgba(TILE_SIZE, TILE_SIZE, rgba)
            .expect("icon tile size matches RGBA buffer");
        cache.borrow_mut().insert(key, bitmap.clone());
        bitmap
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_geometry_and_atlas_tile() {
        let all_alpha = atlas_alpha();
        assert_eq!(all_alpha.len(), TILE_PIXELS * BlinkIcon::ALL.len());
        for &icon in BlinkIcon::ALL {
            assert!(!icon.shapes().is_empty(), "{icon:?} has no shapes");
            assert!(icon.shapes().iter().any(|sh| !sh.ops.is_empty()), "{icon:?} has no ops");
            let start = (icon as usize) * TILE_PIXELS;
            let tile = &all_alpha[start..start + TILE_PIXELS];
            assert!(tile.iter().any(|&a| a > 0), "{icon:?} atlas tile is blank");
            let b = bmp(icon, Color::hex(0x1E232E));
            assert_eq!(b.size(), (TILE_SIZE, TILE_SIZE));
        }
    }
}
