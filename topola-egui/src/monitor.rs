// SPDX-FileCopyrightText: 2026 Topola contributors
//
// SPDX-License-Identifier: MIT OR Apache-2.0

use egui_plot::{Legend, Line, Plot, PlotPoints};
use topola::{MasterInteractor, layout::compounds::ComponentId};

use crate::controller::Controller;

struct AutoplacerMonitorRun {
    component_ids: Vec<ComponentId>,
    component_labels: Vec<String>,
    initial_component_costs: Vec<f64>,
    initial_repulsion_costs: Vec<f64>,
    initial_attraction_costs: Vec<f64>,
    initial_retention_costs: Vec<f64>,
    temperatures: Vec<Vec<[f64; 2]>>,
    acceptance_rates: Vec<Vec<[f64; 2]>>,
    component_cost_ratios: Vec<Vec<[f64; 2]>>,
    repulsion_cost_ratios: Vec<Vec<[f64; 2]>>,
    attraction_cost_ratios: Vec<Vec<[f64; 2]>>,
    retention_cost_ratios: Vec<Vec<[f64; 2]>>,
    last_recorded_step: Option<u64>,
}

impl AutoplacerMonitorRun {
    fn new(controller: &Controller, component_ids: &[ComponentId]) -> Self {
        let board = controller.workspace.board();
        let autoplacer = match &controller.master_interactor {
            MasterInteractor::Autoplacer(interactor) => interactor.autoplacer(),
            _ => unreachable!(),
        };
        let component_labels = component_ids
            .iter()
            .enumerate()
            .map(|(component_index, &component_id)| {
                let component_name = board
                    .component_name(component_id)
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| format!("#{}", component_id.index()));
                format!("{component_name} [{component_index}]")
            })
            .collect::<Vec<_>>();
        let initial_repulsion_costs = component_ids
            .iter()
            .map(|&component_id| {
                autoplacer
                    .component_repulsion_cost(board.layout(), component_id)
                    .max(f64::MIN_POSITIVE)
            })
            .collect::<Vec<_>>();
        let initial_component_costs = component_ids
            .iter()
            .map(|&component_id| {
                autoplacer
                    .component_cost(board, component_id)
                    .max(f64::MIN_POSITIVE)
            })
            .collect::<Vec<_>>();
        let initial_attraction_costs = component_ids
            .iter()
            .map(|&component_id| {
                autoplacer
                    .component_attraction_cost(board.layout(), component_id)
                    .max(f64::MIN_POSITIVE)
            })
            .collect::<Vec<_>>();
        let initial_retention_costs = component_ids
            .iter()
            .map(|&component_id| {
                autoplacer
                    .component_retention_cost(board.layout(), component_id)
                    .max(f64::MIN_POSITIVE)
            })
            .collect::<Vec<_>>();
        Self {
            component_ids: component_ids.to_vec(),
            component_labels,
            initial_component_costs,
            initial_repulsion_costs,
            initial_attraction_costs,
            initial_retention_costs,
            temperatures: vec![Vec::new(); component_ids.len()],
            acceptance_rates: vec![Vec::new(); component_ids.len()],
            component_cost_ratios: vec![Vec::new(); component_ids.len()],
            repulsion_cost_ratios: vec![Vec::new(); component_ids.len()],
            attraction_cost_ratios: vec![Vec::new(); component_ids.len()],
            retention_cost_ratios: vec![Vec::new(); component_ids.len()],
            last_recorded_step: None,
        }
    }

    fn record(&mut self, controller: &Controller) {
        let board = controller.workspace.board();
        let autoplacer = match &controller.master_interactor {
            MasterInteractor::Autoplacer(interactor) => interactor.autoplacer(),
            _ => return,
        };
        let step = *autoplacer.step_counter();

        if self.last_recorded_step == Some(step) {
            return;
        }

        for (component_index, &component_id) in self.component_ids.iter().enumerate() {
            self.temperatures[component_index].push([
                step as f64,
                autoplacer.component_temperatures()[component_index],
            ]);
            self.acceptance_rates[component_index]
                .push([step as f64, autoplacer.acceptance_rates()[component_index]]);

            let current_cost = autoplacer
                .component_cost(board, component_id)
                .max(f64::MIN_POSITIVE);
            self.component_cost_ratios[component_index].push([
                step as f64,
                current_cost / self.initial_component_costs[component_index],
            ]);
            let repulsion_cost = autoplacer
                .component_repulsion_cost(board.layout(), component_id)
                .max(f64::MIN_POSITIVE);
            self.repulsion_cost_ratios[component_index].push([
                step as f64,
                repulsion_cost / self.initial_repulsion_costs[component_index],
            ]);
            let attraction_cost = autoplacer
                .component_attraction_cost(board.layout(), component_id)
                .max(f64::MIN_POSITIVE);
            self.attraction_cost_ratios[component_index].push([
                step as f64,
                attraction_cost / self.initial_attraction_costs[component_index],
            ]);
            let retention_cost = autoplacer
                .component_retention_cost(board.layout(), component_id)
                .max(f64::MIN_POSITIVE);
            self.retention_cost_ratios[component_index].push([
                step as f64,
                retention_cost / self.initial_retention_costs[component_index],
            ]);
        }

        self.last_recorded_step = Some(step);
    }
}

pub struct Monitor {
    autoplacer_run: Option<AutoplacerMonitorRun>,
}

impl Monitor {
    pub fn new() -> Self {
        Self {
            autoplacer_run: None,
        }
    }

    fn maybe_record_autoplacer(&mut self, controller: Option<&Controller>) {
        let Some(controller) = controller else {
            self.autoplacer_run = None;
            return;
        };

        let MasterInteractor::Autoplacer(interactor) = &controller.master_interactor else {
            return;
        };
        let component_ids = interactor.autoplacer().components();
        let must_restart = self.autoplacer_run.as_ref().is_none_or(|run| {
            run.component_ids.as_slice() != component_ids.as_slice()
                || interactor.autoplacer().step_counter() < &run.last_recorded_step.unwrap_or(0)
        });

        if must_restart {
            self.autoplacer_run = Some(AutoplacerMonitorRun::new(controller, component_ids));
        }

        if let Some(run) = &mut self.autoplacer_run {
            run.record(controller);
        }
    }

    pub fn update(
        &mut self,
        ctx: &egui::Context,
        show: &mut bool,
        controller: Option<&Controller>,
    ) {
        self.maybe_record_autoplacer(controller);

        egui::Window::new("Monitor").open(show).show(ctx, |ui| {
            let Some(run) = self.autoplacer_run.as_ref() else {
                ui.label("Autoplacer monitor appears when autoplacer runs.");
                return;
            };

            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.strong("Temperature by component");
                Plot::new("autoplacer_temperatures")
                    .legend(Legend::default())
                    .height(110.0)
                    .x_axis_label("step")
                    .y_axis_label("temperature")
                    .show(ui, |plot_ui| {
                        for (component_index, component_label) in
                            run.component_labels.iter().enumerate()
                        {
                            plot_ui.line(Line::new(
                                component_label.clone(),
                                PlotPoints::from_iter(
                                    run.temperatures[component_index].iter().copied(),
                                ),
                            ));
                        }
                    });

                ui.strong("Acceptance rate by component");
                Plot::new("autoplacer_acceptance_rates")
                    .legend(Legend::default())
                    .height(110.0)
                    .x_axis_label("step")
                    .y_axis_label("acceptance rate")
                    .show(ui, |plot_ui| {
                        for (component_index, component_label) in
                            run.component_labels.iter().enumerate()
                        {
                            plot_ui.line(Line::new(
                                component_label.clone(),
                                PlotPoints::from_iter(
                                    run.acceptance_rates[component_index].iter().copied(),
                                ),
                            ));
                        }
                    });

                ui.strong("Total cost ratio to initial by component");
                Plot::new("autoplacer_component_cost_ratios")
                    .legend(Legend::default())
                    .height(110.0)
                    .reset()
                    .x_axis_label("step")
                    .y_axis_label("total cost ratio to initial")
                    .show(ui, |plot_ui| {
                        for (component_index, component_label) in
                            run.component_labels.iter().enumerate()
                        {
                            plot_ui.line(Line::new(
                                component_label.clone(),
                                PlotPoints::from_iter(
                                    run.component_cost_ratios[component_index].iter().copied(),
                                ),
                            ));
                        }
                    });

                ui.strong("Repulsion cost ratio to initial by component");
                Plot::new("autoplacer_repulsion_cost_ratios")
                    .legend(Legend::default())
                    .height(110.0)
                    .x_axis_label("step")
                    .y_axis_label("repulsion cost ratio to initial")
                    .show(ui, |plot_ui| {
                        for (component_index, component_label) in
                            run.component_labels.iter().enumerate()
                        {
                            plot_ui.line(Line::new(
                                component_label.clone(),
                                PlotPoints::from_iter(
                                    run.repulsion_cost_ratios[component_index].iter().copied(),
                                ),
                            ));
                        }
                    });

                ui.strong("Attraction cost ratio to initial by component");
                Plot::new("autoplacer_attraction_cost_ratios")
                    .legend(Legend::default())
                    .height(110.0)
                    .x_axis_label("step")
                    .y_axis_label("attraction cost ratio to initial")
                    .show(ui, |plot_ui| {
                        for (component_index, component_label) in
                            run.component_labels.iter().enumerate()
                        {
                            plot_ui.line(Line::new(
                                component_label.clone(),
                                PlotPoints::from_iter(
                                    run.attraction_cost_ratios[component_index].iter().copied(),
                                ),
                            ));
                        }
                    });

                ui.strong("Retention cost ratio to initial by component");
                Plot::new("autoplacer_retention_cost_ratios")
                    .legend(Legend::default())
                    .height(110.0)
                    .x_axis_label("step")
                    .y_axis_label("retention cost ratio to initial")
                    .show(ui, |plot_ui| {
                        for (component_index, component_label) in
                            run.component_labels.iter().enumerate()
                        {
                            plot_ui.line(Line::new(
                                component_label.clone(),
                                PlotPoints::from_iter(
                                    run.retention_cost_ratios[component_index].iter().copied(),
                                ),
                            ));
                        }
                    });
            });
        });
    }
}
