//! A setting chosen from a menu.

use rune::{El, Tx};
use rune_kit::{Placement, Select, SelectAppearance, SelectOption};

use super::{theme::kit, widgets::chip};

/// A setting of a toolbar: its name over a menu of its choices.
pub struct SelectChip<S> {
    pub key: &'static str,
    pub title: &'static str,
    pub options: Vec<String>,
    /// What each option means, for screen readers.
    pub details: Vec<Option<String>>,
    pub current: usize,
    pub width: f32,
    pub enabled: bool,
    /// Where the state keeps the key of the open menu.
    pub open_menu: fn(&mut S) -> &mut Option<&'static str>,
    /// Runs as the menu opens, for choices that may have changed meanwhile.
    pub on_open: Option<fn(&mut S)>,
}

impl<S: 'static> SelectChip<S> {
    pub fn build(
        self,
        open: Option<&'static str>,
        pick: impl Fn(&mut S, usize, &mut Tx) + Clone + 'static,
        layer: &mut Vec<El>,
    ) -> El {
        let Self {
            key,
            title,
            options,
            details,
            current,
            width,
            enabled,
            open_menu,
            on_open,
        } = self;
        // Known by their place, not by their words: two may read the same.
        let options = options
            .into_iter()
            .enumerate()
            .map(|(index, label)| SelectOption::new(index.to_string(), label));
        let mut select = Select::options(key, options)
            .label(title)
            .current(Some(&current.to_string()))
            .appearance(SelectAppearance::Field)
            .width(width)
            .menu_width(menu_width(width))
            .placement(Placement::BottomStart)
            .open(open == Some(key))
            .disabled(!enabled)
            .on_toggle(toggle_menu(key, open_menu, on_open))
            .on_close(move |state: &mut S| *open_menu(state) = None)
            .on_choose(move |state: &mut S, id: &str, tx: &mut Tx| {
                *open_menu(state) = None;
                if let Ok(index) = id.parse() {
                    pick(state, index, tx);
                }
            });
        if details.iter().any(Option::is_some) {
            select = select.details(&details);
        }
        chip(title, select.build(kit(), layer))
    }
}

/// The least width of a chip's menu, whose rows say more than its field of
/// `width` points.
pub(super) fn menu_width(width: f32) -> f32 {
    width.max(240.)
}

/// Opens the menu `key`, or closes it when it is the open one; `on_open` runs
/// only as it opens.
pub(super) fn toggle_menu<S>(
    key: &'static str,
    open_menu: fn(&mut S) -> &mut Option<&'static str>,
    on_open: Option<fn(&mut S)>,
) -> impl Fn(&mut S) {
    move |state| {
        let menu = open_menu(state);
        if *menu == Some(key) {
            *menu = None;
            return;
        }
        *menu = Some(key);
        if let Some(on_open) = on_open {
            on_open(state);
        }
    }
}

#[cfg(test)]
mod tests {
    use rune::{Cx, Env, Runtime, col};

    use super::*;

    struct Menu {
        options: Vec<String>,
        current: usize,
        open: Option<&'static str>,
        openings: u32,
    }

    fn view(state: &Menu, _: &mut Cx<Menu>) -> El {
        let mut layer = Vec::new();
        let chip = SelectChip {
            key: "output",
            title: "Uscita",
            options: state.options.clone(),
            details: Vec::new(),
            current: state.current,
            width: 200.,
            enabled: true,
            open_menu: |state: &mut Menu| &mut state.open,
            on_open: Some(|state| state.openings += 1),
        }
        .build(
            state.open,
            |state, index, _| state.current = index,
            &mut layer,
        );
        rune_kit::root(col().w_full().h_full().child(chip), layer)
    }

    fn menu(options: &[&str], current: usize) -> Runtime<Menu> {
        let state = Menu {
            options: options.iter().map(|option| option.to_string()).collect(),
            current,
            open: None,
            openings: 0,
        };
        let mut rt = Runtime::new(state, view, (400., 300.), Env::new(true, 1.));
        rt.frame(0.);
        rt
    }

    #[test]
    fn choices_with_the_same_name_stay_distinct() {
        let mut rt = menu(&["Predefinito", "Monitor", "Monitor"], 2);
        rt.click("output-trigger");
        rt.frame(0.1);
        let checked: Vec<bool> = rt
            .elements()
            .into_iter()
            .filter(|element| element.role == "option")
            .map(|element| element.item_selected)
            .collect();
        assert_eq!(checked, [false, false, true]);

        rt.click("output-option-1");
        assert_eq!((rt.state.current, rt.state.open), (1, None));
    }

    #[test]
    fn the_opening_is_told_once_and_the_closing_is_not() {
        let mut rt = menu(&["Predefinito"], 0);
        rt.click("output-trigger");
        assert_eq!((rt.state.open, rt.state.openings), (Some("output"), 1));
        rt.frame(0.1);

        rt.click("output-option-0");
        assert_eq!((rt.state.open, rt.state.openings), (None, 1));
    }
}
