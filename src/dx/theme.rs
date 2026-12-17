// The page's colour scheme: follow the system, or be held light or dark.
//
// The choice is kept under the key the em-pi app uses for its own, because
// inside its frame this page shares that origin and the two then agree; opened
// on the Pi's own address the key is the page's alone. `assets::served`
// applies a saved choice in the head, so the first paint is already right and
// this only changes it afterwards.

use dioxus::prelude::*;

const KEY: &str = "em-pi-theme";
/// The browser chrome's colour for each scheme, the stylesheet's `--bg`.
const DARK_CHROME: &str = "#090d12";
const LIGHT_CHROME: &str = "#eaf0f2";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Auto,
    Light,
    Dark,
}

impl Theme {
    const ALL: [Theme; 3] = [Theme::Auto, Theme::Light, Theme::Dark];

    pub fn key(self) -> &'static str {
        match self {
            Theme::Auto => "auto",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Theme::Auto => "Auto",
            Theme::Light => "Light",
            Theme::Dark => "Dark",
        }
    }

    fn from_key(key: &str) -> Option<Theme> {
        Theme::ALL.into_iter().find(|theme| theme.key() == key)
    }

    /// The choice a tap on the button moves to.
    pub fn next(self) -> Theme {
        let at = Theme::ALL
            .iter()
            .position(|theme| *theme == self)
            .unwrap_or(0);
        Theme::ALL[(at + 1) % Theme::ALL.len()]
    }
}

/// The saved choice, read after the first paint so the server's markup and the
/// browser's first render are the same.
pub fn use_theme() -> Signal<Theme> {
    let mut theme = use_signal(|| Theme::Auto);
    use_future(move || async move {
        let mut saved = document::eval(&format!(
            "try{{dioxus.send(localStorage.getItem('{KEY}'))}}catch(e){{dioxus.send(null)}}"
        ));
        if let Ok(Some(key)) = saved.recv::<Option<String>>().await {
            if let Some(found) = Theme::from_key(&key) {
                theme.set(found);
            }
        }
    });
    theme
}

/// Show and keep a choice. Private browsing may refuse the write; the page
/// still changes.
pub fn apply(theme: Theme) {
    document::eval(&script(theme));
}

fn script(theme: Theme) -> String {
    let key = theme.key();
    format!(
        "try{{localStorage.setItem('{KEY}','{key}')}}catch(e){{}}\
         var r=document.documentElement;\
         if('{key}'==='auto')delete r.dataset.theme;else r.dataset.theme='{key}';\
         var m=document.querySelector('meta[name=theme-color]');\
         if(m){{var l='{key}'==='light'||('{key}'==='auto'&&matchMedia('(prefers-color-scheme: light)').matches);\
         m.content=l?'{LIGHT_CHROME}':'{DARK_CHROME}'}}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_visits_every_theme_and_comes_back() {
        let mut theme = Theme::Auto;
        let mut seen = Vec::new();
        for _ in Theme::ALL {
            theme = theme.next();
            seen.push(theme.key());
        }
        assert_eq!(seen, ["light", "dark", "auto"]);
    }

    #[test]
    fn a_saved_theme_is_read_back_and_a_stale_one_is_ignored() {
        for theme in Theme::ALL {
            assert!(Theme::from_key(theme.key()) == Some(theme));
        }
        assert!(Theme::from_key("sepia").is_none());
    }

    #[test]
    fn auto_clears_the_forced_scheme_and_the_others_set_it() {
        assert!(script(Theme::Auto).contains("'auto'==='auto'"));
        assert!(script(Theme::Dark).contains("r.dataset.theme='dark'"));
        assert!(script(Theme::Light).contains("setItem('em-pi-theme','light')"));
    }
}
