//! Apps que vienen con Windows y casi nadie usa, para quitar varias a la vez. Se
//! reconocen por el nombre de su paquete, que no cambia con el idioma.
//!
//! Lo que falta aquí, falta a propósito: Game Bar reparte los núcleos de los Ryzen
//! X3D, sin la app de identidad de Xbox no se entra en Minecraft ni en Forza, y
//! «Obtener ayuda» contiene los solucionadores de problemas de Windows.
use super::{Entry, Method, Programs};
use crate::launcher::fold;

/// Retiradas por Microsoft o solo con noticias, trucos y encuestas. Salen marcadas.
const IDLE: [&str; 22] = [
    "Microsoft.3DBuilder",
    // Cortana.
    "Microsoft.549981C3F5F10",
    "Microsoft.BingFinance",
    "Microsoft.BingFoodAndDrink",
    "Microsoft.BingHealthAndFitness",
    "Microsoft.BingNews",
    "Microsoft.BingSports",
    "Microsoft.BingTravel",
    "Microsoft.Getstarted",
    "Microsoft.Messaging",
    "Microsoft.NetworkSpeedTest",
    "Microsoft.News",
    "Microsoft.Office.Sway",
    "Microsoft.OneConnect",
    "Microsoft.People",
    "Microsoft.Print3D",
    "Microsoft.SkypeApp",
    "Microsoft.Wallet",
    "Microsoft.Windows.DevHome",
    "Microsoft.WindowsFeedbackHub",
    "Microsoft.WindowsMaps",
    // Compañero de consola, sustituida por la app Xbox en 2020.
    "Microsoft.XboxApp",
];
/// A algunos les sirven o guardan cosas suyas: se ofrecen sin marcar.
const MAYBE: [&str; 32] = [
    "4DF9E0F8.Netflix",
    "7EE7776C.LinkedInforWindows",
    "AmazonVideo.PrimeVideo",
    "BytedancePte.Ltd.TikTok",
    "Clipchamp.Clipchamp",
    "Disney.37853FC22B2CE",
    "FACEBOOK.FACEBOOK",
    "Facebook.InstagramBeta",
    "king.com.BubbleWitch3Saga",
    "king.com.CandyCrushFriends",
    "king.com.CandyCrushSaga",
    "king.com.CandyCrushSodaSaga",
    "Microsoft.BingWeather",
    "Microsoft.Copilot",
    "Microsoft.Microsoft3DViewer",
    "Microsoft.MicrosoftJournal",
    "Microsoft.MicrosoftOfficeHub",
    "Microsoft.MicrosoftSolitaireCollection",
    // Quien use unas gafas de realidad mixta la necesita.
    "Microsoft.MixedReality.Portal",
    // Paint 3D. El Paint de siempre es `Microsoft.Paint`.
    "Microsoft.MSPaint",
    "Microsoft.Office.OneNote",
    "Microsoft.OutlookForWindows",
    "Microsoft.PowerAutomateDesktop",
    "Microsoft.Todos",
    "Microsoft.Whiteboard",
    "microsoft.windowscommunicationsapps",
    "Microsoft.YourPhone",
    "Microsoft.ZuneVideo",
    "MicrosoftCorporationII.MicrosoftFamily",
    "MicrosoftCorporationII.QuickAssist",
    "MicrosoftTeams",
    "MSTeams",
];
/// Las que caben en la ventana. Al quitar unas aparecen las siguientes.
pub const LIMIT: usize = 20;

/// Una app de la lista y si se va a quitar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub app: Entry,
    pub on: bool,
}

/// `None` si la app no sobra. Si sobra, dice si se marca desde el principio.
fn idle(app: &Entry) -> Option<bool> {
    // «Microsoft.BingNews_4.55.1.0_x64__8wekyb3d8bbwe».
    let package = app.key.split('_').next()?;
    let listed = |list: &[&str]| list.iter().any(|name| name.eq_ignore_ascii_case(package));
    match app.method {
        Method::Store if listed(&IDLE) => Some(true),
        Method::Store if listed(&MAYBE) => Some(false),
        _ => None,
    }
}
impl Programs {
    /// Apps de Windows que se pueden quitar. Primero, las que nadie echa de menos.
    pub fn spare(&self) -> Vec<Pick> {
        if self.busy() {
            return vec![];
        }
        let mut picks: Vec<Pick> = self
            .data
            .entries
            .iter()
            .filter_map(|app| {
                Some(Pick {
                    on: idle(app)?,
                    app: app.clone(),
                })
            })
            .collect();
        picks.sort_by_cached_key(|pick| (!pick.on, fold(&pick.app.name)));
        picks.truncate(LIMIT);
        picks
    }
    pub fn has_spare(&self) -> bool {
        !self.busy() && self.data.entries.iter().any(|app| idle(app).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::store_app, *};

    fn verdict(package: &str) -> Option<bool> {
        idle(&store_app(package, package))
    }

    #[test]
    fn only_listed_packages_are_offered() {
        assert_eq!(verdict("Microsoft.BingNews"), Some(true));
        assert_eq!(verdict("microsoft.bingnews"), Some(true));
        assert_eq!(verdict("Microsoft.YourPhone"), Some(false));
        // Las que un juego o Windows necesitan no salen nunca.
        for needed in [
            "Microsoft.XboxGamingOverlay",
            "Microsoft.XboxIdentityProvider",
            "Microsoft.Xbox.TCUI",
            "Microsoft.GamingApp",
            "Microsoft.GamingServices",
            "Microsoft.GetHelp",
            "Microsoft.Paint",
            "Microsoft.WindowsStore",
            "Microsoft.BingNewsPlus",
        ] {
            assert_eq!(verdict(needed), None, "{needed}");
        }
        // Un programa de escritorio con el mismo nombre no es la app de Windows.
        let mut desktop = store_app("Microsoft.BingNews", "Noticias");
        desktop.method = Method::Settings;
        assert_eq!(idle(&desktop), None);
    }

    #[test]
    fn no_package_is_listed_twice() {
        let mut names: Vec<_> = IDLE
            .iter()
            .chain(&MAYBE)
            .map(|n| n.to_lowercase())
            .collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), IDLE.len() + MAYBE.len());
    }

    #[test]
    fn the_ones_nobody_misses_go_first() {
        let programs = super::super::tests::preinstalled();
        let picks = programs.spare();
        assert_eq!(picks.iter().filter(|pick| pick.on).count(), 6);
        assert!(picks.is_sorted_by_key(|pick| !pick.on));
        assert!(programs.has_spare() && picks.len() == 17);
        assert!(!super::super::tests::fixture().has_spare());
    }
}
