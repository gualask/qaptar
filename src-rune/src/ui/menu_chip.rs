//! A toolbar setting whose menu says more than a name for each choice.

use rune::{El, Tx};
use rune_kit::{Menu, MenuItem, Placement, Select, SelectAppearance, SelectOption};

use super::{
    select_chip::{menu_width, toggle_menu},
    theme::kit,
    widgets::chip,
};

/// Looks like a `SelectChip`, over a menu of rows with an explanation or a
/// badge, or of actions.
pub struct MenuChip<S> {
    pub key: &'static str,
    pub title: &'static str,
    /// What is chosen; `None` shows `placeholder`.
    pub value: Option<String>,
    pub placeholder: &'static str,
    /// What the value stands for in full, over the rows.
    pub heading: Option<String>,
    pub width: f32,
    pub enabled: bool,
    /// Where the state keeps the key of the open menu.
    pub open_menu: fn(&mut S) -> &mut Option<&'static str>,
    /// Runs as the menu opens, for rows that may have changed meanwhile.
    pub on_open: Option<fn(&mut S)>,
}

type RowAction<S> = Box<dyn Fn(&mut S, &mut Tx)>;

/// A row of the menu, and what choosing it does once the menu has closed.
pub struct MenuRow<S> {
    item: MenuItem,
    run: RowAction<S>,
}

impl<S: 'static> MenuRow<S> {
    pub fn new(item: MenuItem, run: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        Self {
            item,
            run: Box::new(run),
        }
    }

    fn closing(self, open_menu: fn(&mut S) -> &mut Option<&'static str>) -> MenuItem {
        let run = self.run;
        self.item.on_select_tx(move |state: &mut S, tx| {
            *open_menu(state) = None;
            run(state, tx);
        })
    }
}

impl<S: 'static> MenuChip<S> {
    pub fn build(
        self,
        open: Option<&'static str>,
        rows: Vec<MenuRow<S>>,
        layer: &mut Vec<El>,
    ) -> El {
        let open = self.enabled && open == Some(self.key);
        let open_menu = self.open_menu;
        let mut menu = Menu::new(self.key)
            .label(self.title)
            .trigger(self.field(open))
            .open(open)
            .placement(Placement::BottomStart)
            .min_width(menu_width(self.width))
            .on_close(move |state: &mut S| *open_menu(state) = None);
        if let Some(heading) = self.heading {
            menu = menu.group_label(heading);
        }
        let menu = rows
            .into_iter()
            .fold(menu, |menu, row| menu.item(row.closing(open_menu)));
        chip(self.title, menu.build(kit(), layer))
    }

    /// The field that shows the value and opens the menu.
    fn field(&self, open: bool) -> El {
        const CHOSEN: &str = "chosen";
        let chosen = self
            .value
            .as_deref()
            .map(|value| SelectOption::new(CHOSEN, value));
        Select::options(format!("{}-field", self.key), chosen)
            .label(self.title)
            .current(Some(CHOSEN))
            .placeholder(self.placeholder)
            .appearance(SelectAppearance::Field)
            .width(self.width)
            .open(open)
            .disabled(!self.enabled)
            .on_toggle(toggle_menu(self.key, self.open_menu, self.on_open))
            .trigger(kit())
            // The kit's field shows its ring after a click too, also when
            // focus only falls on it from a button that went away.
            .focus_visible_within_ring(1., -1., kit().c.border_focus)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime, col};

    #[derive(Default)]
    struct Model {
        chosen: Option<String>,
        open: Option<&'static str>,
        openings: u32,
    }

    fn view(state: &Model, _: &mut Cx<Model>) -> El {
        let mut layer = Vec::new();
        let chip = MenuChip {
            key: "model",
            title: "Modello",
            value: state.chosen.clone(),
            placeholder: "Nessuno",
            heading: None,
            width: 160.,
            enabled: true,
            open_menu: |state: &mut Model| &mut state.open,
            on_open: Some(|state| state.openings += 1),
        }
        .build(
            state.open,
            vec![MenuRow::new(
                MenuItem::new("Veloce")
                    .key("fast")
                    .badge("528 MB da scaricare"),
                |state: &mut Model, _| state.chosen = Some("Veloce".into()),
            )],
            &mut layer,
        );
        rune_kit::root(col().w_full().h_full().child(chip), layer)
    }

    #[test]
    fn a_choice_is_made_from_the_menu_the_field_opens() {
        let mut rt = Runtime::new(Model::default(), view, (400., 300.), Env::new(true, 1.));
        rt.frame(0.);
        rt.click("model-field-trigger");
        assert_eq!((rt.state.open, rt.state.openings), (Some("model"), 1));
        rt.frame(0.1);

        rt.click("fast");
        assert_eq!(rt.state.chosen.as_deref(), Some("Veloce"));
        assert_eq!((rt.state.open, rt.state.openings), (None, 1));
    }
}
