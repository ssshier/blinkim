//! Fluent UI Emoji 2D Top 50 reaction picker dialog for BlinkIM Desktop.

use crate::state::{BlinkApp, UiActions};
use crate::stickers::{self, FLUENT_2D_STICKERS};
use crate::theme::DshPalette;
use blink_i18n::Locale;
use cpui::{CursorIcon, Ui};

pub(super) const REACT_PICKER_DIALOG_KEY: &str = "react_msg_dialog";
const COLS: usize = 10;

impl BlinkApp {
    pub(super) fn render_reaction_picker_dialog(
        &mut self,
        ui: &mut Ui<'_>,
        pal: DshPalette,
        act: &mut UiActions,
    ) {
        if let Some(mid) = act.open_react_picker.take() {
            self.react_picker_msg = Some(mid);
            ui.open_dialog(REACT_PICKER_DIALOG_KEY);
        }

        let title = self.i18n.t("action-react");
        let action_close = self.i18n.t("action-close");
        let use_zh = self.i18n.locale() == Locale::ZhCn;
        let hover_bg = pal.tint_soft(self.dark_mode);

        ui.dialog(REACT_PICKER_DIALOG_KEY)
            .title(&title)
            .children(|ui| {
                ui.column().w(456).gap(10).children(|ui| {
                    for row in FLUENT_2D_STICKERS.chunks(COLS) {
                        ui.row().w_fill().gap(4).items_center().children(|ui| {
                            for def in row {
                                let label = if use_zh { def.label_zh } else { def.label_en };
                                let (_, resp) = ui
                                    .row()
                                    .w(42)
                                    .h(42)
                                    .items_center()
                                    .justify_center()
                                    .rounded(10)
                                    .hover(|s| s.bg(hover_bg))
                                    .children_with_response(|ui| {
                                        if let Some(bmp) = stickers::bitmap(def.id) {
                                            ui.image(&bmp).size(30.0, 30.0).alt(label);
                                        } else {
                                            ui.text(def.emoji).text_size(22);
                                        }
                                    });
                                if resp.hovered() {
                                    ui.set_cursor(CursorIcon::Pointer);
                                }
                                if resp.clicked() {
                                    if let Some(mid) = self.react_picker_msg.take() {
                                        act.react_msg = Some((mid, def.emoji.to_string()));
                                    }
                                    ui.close_dialog(REACT_PICKER_DIALOG_KEY);
                                }
                            }
                        });
                    }

                    ui.row().w_fill().children(|ui| {
                        ui.spacer();
                        if ui.button(&action_close).ghost().clicked() {
                            self.react_picker_msg = None;
                            ui.close_dialog(REACT_PICKER_DIALOG_KEY);
                        }
                    });
                });
            });

        if ui.dialog_dismissed(REACT_PICKER_DIALOG_KEY) {
            self.react_picker_msg = None;
        }
    }
}
