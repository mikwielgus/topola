// SPDX-FileCopyrightText: 2026 Topola contributors
//
// SPDX-License-Identifier: MIT OR Apache-2.0

use std::ops::ControlFlow;

use derive_getters::Getters;

use crate::{
    AutoplacerSchedule, autoplacer::Autoplacer, board::Board, selections::ComponentSelection,
};

#[derive(Getters)]
pub struct Jostler {
    autoplacer: Autoplacer,
}

impl Jostler {
    pub fn new(board: &Board, selection: ComponentSelection, schedule: AutoplacerSchedule) -> Self {
        let infringees_selection = board.components_infringees(selection);

        Self {
            autoplacer: Autoplacer::new(board, infringees_selection, schedule),
        }
    }

    pub fn step(&mut self, board: &mut Board) -> ControlFlow<()> {
        crate::profile_function!();

        self.autoplacer.step(board)
    }
}
