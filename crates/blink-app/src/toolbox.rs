//! Desktop Toolbox plugin registry (`ToolboxRegistry`).
//!
//! Centralizes built-in LAN utility tools (Clipboard, Quick Drop, TOTP Vault)
//! so navigation, badges, and future tools share a single metadata contract.

use crate::icons::BlinkIcon;
use crate::state::NavView;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolId {
    Clipboard,
    QuickDrop,
    Totp,
}

#[derive(Debug, Clone, Copy)]
pub struct ToolDescriptor {
    #[allow(dead_code)]
    pub id: ToolId,
    pub nav: NavView,
    pub i18n_label_key: &'static str,
    pub icon: BlinkIcon,
}

pub struct ToolboxRegistry;

impl ToolboxRegistry {
    pub const BUILTIN: &'static [ToolDescriptor] = &[
        ToolDescriptor {
            id: ToolId::Clipboard,
            nav: NavView::Clipboard,
            i18n_label_key: "nav-clipboard",
            icon: BlinkIcon::Clipboard,
        },
        ToolDescriptor {
            id: ToolId::QuickDrop,
            nav: NavView::QuickDrop,
            i18n_label_key: "nav-quick-drop",
            icon: BlinkIcon::Forward,
        },
        ToolDescriptor {
            id: ToolId::Totp,
            nav: NavView::Totp,
            i18n_label_key: "nav-totp",
            icon: BlinkIcon::KeyRound,
        },
    ];

    pub fn tools() -> &'static [ToolDescriptor] {
        Self::BUILTIN
    }

    #[allow(dead_code)]
    pub fn by_nav(nav: NavView) -> Option<&'static ToolDescriptor> {
        Self::BUILTIN.iter().find(|t| t.nav == nav)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_exposes_all_builtin_tools_with_unique_ids() {
        let tools = ToolboxRegistry::tools();
        assert_eq!(tools.len(), 3);
        assert_eq!(ToolboxRegistry::by_nav(NavView::Clipboard).unwrap().id, ToolId::Clipboard);
        assert_eq!(ToolboxRegistry::by_nav(NavView::QuickDrop).unwrap().id, ToolId::QuickDrop);
        assert_eq!(ToolboxRegistry::by_nav(NavView::Totp).unwrap().id, ToolId::Totp);
        assert!(ToolboxRegistry::by_nav(NavView::Chat).is_none());
    }
}
