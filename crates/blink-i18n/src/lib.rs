//! `blink-i18n`: Fluent-based localization (Chinese, English, Japanese, Korean).

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use unic_langid::LanguageIdentifier;

const ZH_CN_FTL: &str = include_str!("../locales/zh-CN/main.ftl");
const EN_US_FTL: &str = include_str!("../locales/en-US/main.ftl");
const JA_JP_FTL: &str = include_str!("../locales/ja-JP/main.ftl");
const KO_KR_FTL: &str = include_str!("../locales/ko-KR/main.ftl");
const ZH_CN_BACKUP_FTL: &str = include_str!("../locales/zh-CN/backup.ftl");
const EN_US_BACKUP_FTL: &str = include_str!("../locales/en-US/backup.ftl");
const JA_JP_BACKUP_FTL: &str = include_str!("../locales/ja-JP/backup.ftl");
const KO_KR_BACKUP_FTL: &str = include_str!("../locales/ko-KR/backup.ftl");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locale {
    ZhCn,
    EnUs,
    JaJp,
    KoKr,
}

impl Locale {
    pub const ALL: [Locale; 4] = [Locale::ZhCn, Locale::EnUs, Locale::JaJp, Locale::KoKr];

    pub fn tag(self) -> &'static str {
        match self {
            Locale::ZhCn => "zh-CN",
            Locale::EnUs => "en-US",
            Locale::JaJp => "ja-JP",
            Locale::KoKr => "ko-KR",
        }
    }

    pub fn from_tag(tag: &str) -> Option<Self> {
        match tag.trim() {
            "zh-CN" | "zh_CN" | "zh" => Some(Locale::ZhCn),
            "en-US" | "en_US" | "en" => Some(Locale::EnUs),
            "ja-JP" | "ja_JP" | "ja" => Some(Locale::JaJp),
            "ko-KR" | "ko_KR" | "ko" => Some(Locale::KoKr),
            _ => None,
        }
    }

    pub fn native_name(self) -> &'static str {
        match self {
            Locale::ZhCn => "简体中文",
            Locale::EnUs => "English",
            Locale::JaJp => "日本語",
            Locale::KoKr => "한국어",
        }
    }

    pub fn short_code(self) -> &'static str {
        match self {
            Locale::ZhCn => "中",
            Locale::EnUs => "EN",
            Locale::JaJp => "日",
            Locale::KoKr => "한",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Locale::ZhCn => Locale::EnUs,
            Locale::EnUs => Locale::JaJp,
            Locale::JaJp => Locale::KoKr,
            Locale::KoKr => Locale::ZhCn,
        }
    }
}

pub struct I18n {
    locale: Locale,
    bundle: FluentBundle<FluentResource>,
}

impl I18n {
    pub fn new(locale: Locale) -> Self {
        let (source, backup_source) = match locale {
            Locale::ZhCn => (ZH_CN_FTL, ZH_CN_BACKUP_FTL),
            Locale::EnUs => (EN_US_FTL, EN_US_BACKUP_FTL),
            Locale::JaJp => (JA_JP_FTL, JA_JP_BACKUP_FTL),
            Locale::KoKr => (KO_KR_FTL, KO_KR_BACKUP_FTL),
        };
        let langid: LanguageIdentifier = locale.tag().parse().expect("valid langid");
        let mut bundle = FluentBundle::new(vec![langid]);
        bundle.set_use_isolating(false);
        let res = FluentResource::try_new(source.to_string()).expect("valid FTL resource");
        bundle.add_resource(res).expect("add FTL resource");
        let backup_res = FluentResource::try_new(backup_source.to_string()).expect("valid backup FTL resource");
        bundle.add_resource(backup_res).expect("add backup FTL resource");
        Self { locale, bundle }
    }

    pub fn locale(&self) -> Locale {
        self.locale
    }

    pub fn t(&self, key: &str) -> String {
        self.t_args(key, None)
    }

    pub fn t_vars(&self, key: &str, vars: &[(&str, &str)]) -> String {
        let mut args = FluentArgs::new();
        for (k, v) in vars {
            args.set(*k, *v);
        }
        self.t_args(key, Some(&args))
    }

    pub fn t_args(&self, key: &str, args: Option<&FluentArgs<'_>>) -> String {
        let Some(msg) = self.bundle.get_message(key) else {
            return key.to_string();
        };
        let Some(pattern) = msg.value() else {
            return key.to_string();
        };
        let mut errors = Vec::new();
        self.bundle
            .format_pattern(pattern, args, &mut errors)
            .into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_all_four_locales() {
        let zh = I18n::new(Locale::ZhCn);
        let en = I18n::new(Locale::EnUs);
        let ja = I18n::new(Locale::JaJp);
        let ko = I18n::new(Locale::KoKr);
        assert_eq!(zh.t("nav-messages"), "消息会话");
        assert_eq!(en.t("nav-messages"), "Messages");
        assert_eq!(ja.t("nav-messages"), "メッセージ");
        assert_eq!(ko.t("nav-messages"), "메시지");
        assert_eq!(zh.locale().tag(), "zh-CN");
        assert_eq!(ja.locale().tag(), "ja-JP");
        assert_eq!(ko.locale().tag(), "ko-KR");
        assert_ne!(ko.t("webdav-remove-folder"), ko.t("action-remove-member"));
        for bundle in [&zh, &en, &ja, &ko] {
            for key in [
                "webdav-remove-folder",
                "action-remove-attachment",
                "toast-file-dialog-unavailable",
                "notif-preview-image",
                "notif-preview-file",
                "notif-preview-clipboard",
                "toast-sync-keys-no-peer",
                "update-settings-title",
                "update-privacy-caption",
                "update-btn-manual-check",
                "update-btn-update",
                "update-btn-cancel",
                "update-btn-restart-now",
                "update-btn-later",
                "update-btn-retry",
                "update-ready-effective",
                "update-later-toast",
                "update-toast-manual-install",
                "update-release-notes-title",
                "update-nav-dot-tip",
            ] {
                assert_ne!(bundle.t(key), key, "missing key {key} in {:?}", bundle.locale());
            }
            for key in ["search-placeholder", "search-chat-tip", "clip-stream-subtitle"] {
                let rendered = bundle.t_vars(key, &[("shortcut", "Ctrl+K")]);
                assert!(
                    rendered.contains("Ctrl+K"),
                    "expected shortcut interpolation for {key} in {:?}, got {rendered}",
                    bundle.locale()
                );
            }
        }
    }
}
