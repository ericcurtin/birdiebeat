// SPDX-License-Identifier: Apache-2.0
pub mod awards;
pub mod clubs;
pub mod coach;
pub mod rounds;
pub mod settings;
pub mod sync;
pub mod today;
pub mod unlock;
pub mod welcome;

use crate::model::Origin;
use dioxus::prelude::*;

/// Position of a pressed row. Its children ignore the pointer, so the element offset is the row's.
pub fn origin(e: &MouseEvent) -> Option<Origin> {
    let (client, element) = (e.client_coordinates(), e.element_coordinates());
    // Keyboard presses carry no position.
    (client.y > 0.0).then_some(Origin { top: client.y - element.y, height: 72.0 })
}

pub fn origin_style(origin: Option<Origin>) -> String {
    origin.map(|o| format!("--from-top:{:.0}px;--from-height:{:.0}px", o.top.max(0.0), o.height)).unwrap_or_default()
}
