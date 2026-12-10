//! Reusable controls (amber plan, section 3). A widget knows only the theme and its own data:
//! no view model, no commands and no user-facing strings of its own (callers pass the text).
//! Every color and size comes from `UiTheme`.

pub mod backdrop;
pub mod button;
pub mod choice_chip;
pub mod empty_state;
pub mod frame;
pub mod icon_button;
pub mod icons;
pub mod level_meter;
pub mod mark;
pub mod metric_row;
pub mod nav_item;
pub mod number_input;
pub mod select;
pub mod state;
pub mod status_badge;
pub mod svg_texture;
pub mod text_input;
pub mod toggle;
